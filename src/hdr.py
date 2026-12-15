"""
HDR -> SDR conversion branch.

HandBrake (the default video path) has no real tone mapping: an HDR10/HLG source
re-encoded to 8-bit BT.709 comes out dull. For those files we bypass HandBrake and
run a single ffmpeg pass (decode -> crop -> scale in linear light -> tone map ->
BT.709 -> libx264 on CPU). No intermediate files, no hardware encoders.

Video/audio parameters are read from the same HandBrake preset the normal path
uses (``4Xmovie`` / ``4Xseries``), so the output stays consistent with it.

Deliberate differences from the HandBrake path:
  * Framerate is kept as the source's (the preset's "30 cfr" is not replicated).
  * Subtitles are dropped (the preset selects none; burn-in is not implemented).
  * DRC is not replicated (ffmpeg has no equivalent); a lookahead limiter runs
    after the gain so the +gain from the preset cannot clip.
"""

from __future__ import annotations

import logging
import re
import shutil
import subprocess
from . import platform_ops
import threading
import time
from functools import lru_cache
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Tuple

from .audio_tracks import (
    MediaProbeResult,
    _find_preset_dict,
    get_preset_audio_params,
    probe_media_file,
)
from .config import Config
from .converter import ConversionResult, ProcessHandle, VideoConverter, _drain_pipe, _format_eta

logger = logging.getLogger(__name__)

Crop = Tuple[int, int, int, int]  # width, height, x, y

SUPPORTED_TONEMAPPERS = ("hable", "mobius", "reinhard", "clip")
_MIN_CROP_PX = 8  # ignore crops smaller than this on every side (noise)
_CROP_SAMPLES = 5
_CROP_SAMPLE_SECONDS = 2
_MIXDOWN_CHANNELS = {"mono": 1, "stereo": 2, "dpl1": 2, "dpl2": 2, "5point1": 6, "6point1": 7, "7point1": 8}


# ---------------------------------------------------------------------------
# Preset parameters
# ---------------------------------------------------------------------------

def get_preset_video_params(preset_name: str, presets_path: Optional[Path] = None) -> Dict[str, Any]:
    """Read the x264 / picture parameters of a HandBrake preset (with sane defaults)."""
    params: Dict[str, Any] = {
        "quality_type": 2,  # 2 = constant quality (RF), 1 = average bitrate
        "rf": 22.0,
        "avg_bitrate": 6000,
        "x264_preset": "slow",
        "profile": "high",
        "level": "4.1",
        "max_w": 1920,
        "max_h": 1080,
        "allow_upscale": False,
        "autocrop": True,
        "container": "mp4",
    }
    preset = _find_preset_dict(preset_name, presets_path=presets_path)
    if not preset:
        return params

    def _num(key: str, cast, fallback):
        try:
            value = preset.get(key)
            return cast(value) if value not in (None, "") else fallback
        except (TypeError, ValueError):
            return fallback

    params["quality_type"] = _num("VideoQualityType", int, params["quality_type"])
    params["rf"] = _num("VideoQualitySlider", float, params["rf"])
    params["avg_bitrate"] = _num("VideoAvgBitrate", int, params["avg_bitrate"])
    params["x264_preset"] = str(preset.get("VideoPreset") or params["x264_preset"])
    params["profile"] = str(preset.get("VideoProfile") or params["profile"])
    params["level"] = str(preset.get("VideoLevel") or params["level"])
    params["max_w"] = _num("PictureWidth", int, params["max_w"]) or params["max_w"]
    params["max_h"] = _num("PictureHeight", int, params["max_h"]) or params["max_h"]
    params["allow_upscale"] = bool(preset.get("PictureAllowUpscaling", False))
    params["autocrop"] = bool(preset.get("PictureAutoCrop", True))
    params["container"] = "matroska" if "mkv" in str(preset.get("FileFormat", "")).lower() else "mp4"
    return params


# ---------------------------------------------------------------------------
# Crop detection
# ---------------------------------------------------------------------------

def _parse_cropdetect(stderr: str) -> Optional[Crop]:
    """Return the last ``crop=w:h:x:y`` reported by cropdetect (largest area seen)."""
    found = re.findall(r"crop=(\d+):(\d+):(\d+):(\d+)", stderr)
    if not found:
        return None
    w, h, x, y = (int(v) for v in found[-1])
    return (w, h, x, y)


def merge_crops(crops: List[Crop], width: int, height: int) -> Optional[Crop]:
    """Union (least aggressive) of several crop boxes; None when no meaningful crop.

    Samples whose box covers less than 40% of the frame are discarded: they are
    almost always black/dark frames fooling cropdetect, not real borders.
    """
    full = width * height
    usable = [c for c in crops if c[0] * c[1] >= 0.4 * full]
    if not usable:
        return None
    left = min(c[2] for c in usable)
    top = min(c[3] for c in usable)
    right = max(c[2] + c[0] for c in usable)
    bottom = max(c[3] + c[1] for c in usable)

    # Snap to the frame and drop sub-threshold borders
    left = left if left >= _MIN_CROP_PX else 0
    top = top if top >= _MIN_CROP_PX else 0
    right = right if (width - right) >= _MIN_CROP_PX else width
    bottom = bottom if (height - bottom) >= _MIN_CROP_PX else height

    cw, ch = right - left, bottom - top
    cw -= cw % 2
    ch -= ch % 2
    if (cw, ch, left, top) == (width, height, 0, 0) or cw <= 0 or ch <= 0:
        return None
    return (cw, ch, left, top)


def detect_crop(
    input_file: Path,
    probe: MediaProbeResult,
    ffmpeg_bin: Optional[str] = None,
    runner: Callable[..., Any] = subprocess.run,
) -> Optional[Crop]:
    """Sample a few short windows across the file and return a safe crop box (or None)."""
    if not (probe.width and probe.height and probe.duration_seconds):
        return None
    binary = ffmpeg_bin or Config.FFMPEG_BIN
    crops: List[Crop] = []
    for i in range(_CROP_SAMPLES):
        start = probe.duration_seconds * (i + 1) / (_CROP_SAMPLES + 1)
        try:
            proc = runner(
                [
                    binary, "-hide_banner", "-nostdin",
                    "-ss", f"{start:.2f}", "-i", str(input_file),
                    "-t", str(_CROP_SAMPLE_SECONDS),
                    # No explicit limit: the default scales with bit depth (a bare 24 is a raw 10-bit code)
                    "-vf", "cropdetect=round=2:reset=0",
                    "-an", "-sn", "-dn", "-f", "null", "-",
                ],
                capture_output=True, text=True, timeout=120, check=False,
            )
        except Exception as exc:  # timeout, missing binary...
            logger.warning("cropdetect failed at %.0fs: %s", start, exc)
            continue
        crop = _parse_cropdetect(proc.stderr or "")
        if crop:
            crops.append(crop)
    return merge_crops(crops, probe.width, probe.height)


# ---------------------------------------------------------------------------
# Command construction (pure functions: unit-testable without running ffmpeg)
# ---------------------------------------------------------------------------

def compute_output_size(cw: int, ch: int, max_w: int, max_h: int, allow_upscale: bool) -> Tuple[int, int]:
    """Fit (cw, ch) inside (max_w, max_h) keeping aspect ratio, even dimensions."""
    scale = min(max_w / cw, max_h / ch)
    if not allow_upscale:
        scale = min(scale, 1.0)
    if scale == 1.0:
        return cw - cw % 2, ch - ch % 2
    out_w = max(2, int(round(cw * scale / 2)) * 2)
    out_h = max(2, int(round(ch * scale / 2)) * 2)
    return out_w, out_h


def build_video_filter(
    probe: MediaProbeResult,
    out_size: Tuple[int, int],
    crop: Optional[Crop] = None,
    tonemap: str = "hable",
) -> str:
    """Filtergraph: crop -> scale+linearise -> BT.709 primaries -> tone map -> BT.709 8-bit.

    The resize happens in linear light (first zscale) and the input colour tags are
    passed explicitly, so a partially tagged file does not depend on ffmpeg guessing.
    """
    tin = "arib-std-b67" if probe.hdr_kind == "hlg" else "smpte2084"
    matrix = probe.color_space if probe.color_space in {"bt2020nc", "bt2020c"} else "bt2020nc"
    rng = "full" if probe.color_range == "pc" else "limited"
    tm = tonemap if tonemap in SUPPORTED_TONEMAPPERS else "hable"
    out_w, out_h = out_size

    chain: List[str] = []
    if crop:
        cw, ch, x, y = crop
        chain.append(f"crop={cw}:{ch}:{x}:{y}")
    chain += [
        f"zscale=tin={tin}:min={matrix}:pin=bt2020:rin={rng}:t=linear:npl=100:w={out_w}:h={out_h}:f=lanczos",
        "format=gbrpf32le",
        "zscale=p=bt709",
        f"tonemap=tonemap={tm}:desat=0",
        "zscale=t=bt709:m=bt709:r=limited",
        "format=yuv420p",
        # Tag the frames themselves: recent ffmpeg versions let frame properties win over the
        # -color_* output options, which can leave the file untagged (observed with ffmpeg 9.1).
        "setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv",
    ]
    return ",".join(chain)


def build_audio_filter(gain_db: float, stereo: bool) -> str:
    """Downmix first, then gain, then a lookahead limiter at ~-1 dBFS."""
    parts: List[str] = []
    if stereo:
        parts.append("aformat=channel_layouts=stereo")
    if gain_db:
        parts.append(f"volume={gain_db:g}dB")
    parts.append("alimiter=limit=0.89:level=disabled")
    return ",".join(parts)


def build_hdr_ffmpeg_cmd(
    *,
    ffmpeg_bin: str,
    input_file: Path,
    output_file: Path,
    probe: MediaProbeResult,
    audio_stream_indices: List[int],
    video: Dict[str, Any],
    audio: Dict[str, Any],
    crop: Optional[Crop],
    tonemap: str = "hable",
) -> List[str]:
    """Assemble the full ffmpeg command line."""
    src_w = crop[0] if crop else (probe.width or video["max_w"])
    src_h = crop[1] if crop else (probe.height or video["max_h"])
    out_size = compute_output_size(src_w, src_h, video["max_w"], video["max_h"], video["allow_upscale"])

    cmd: List[str] = [
        ffmpeg_bin, "-hide_banner", "-nostdin", "-y",
        "-loglevel", "error", "-nostats", "-progress", "pipe:1",
        "-i", str(input_file),
        "-map", "0:v:0",
    ]
    if audio_stream_indices:
        for idx in audio_stream_indices:
            cmd += ["-map", f"0:{idx}"]
    else:
        cmd += ["-map", "0:a:0?"]  # same as the preset's "first track" behaviour
    cmd += ["-map_metadata", "0", "-map_chapters", "0", "-sn", "-dn"]

    cmd += ["-vf", build_video_filter(probe, out_size, crop, tonemap)]
    cmd += ["-c:v", "libx264", "-preset", video["x264_preset"]]
    if video["quality_type"] == 1:
        cmd += ["-b:v", f"{video['avg_bitrate']}k"]
    else:
        cmd += ["-crf", f"{video['rf']:g}"]
    if video["profile"].lower() not in ("", "auto"):
        cmd += ["-profile:v", video["profile"].lower()]
    if video["level"].lower() not in ("", "auto"):
        cmd += ["-level:v", video["level"]]
    cmd += [
        "-pix_fmt", "yuv420p",
        "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
    ]

    channels = _MIXDOWN_CHANNELS.get(str(audio["mixdown"]).lower())
    cmd += ["-c:a", "aac", "-b:a", f"{audio['bitrate']}k"]
    if channels:
        cmd += ["-ac", str(channels)]
    cmd += ["-af", build_audio_filter(float(audio["gain"] or 0), stereo=(channels == 2))]

    if video["container"] == "mp4":
        cmd += ["-movflags", "+faststart"]
    cmd += ["-f", video["container"], str(output_file)]
    return cmd


# ---------------------------------------------------------------------------
# Execution
# ---------------------------------------------------------------------------

@lru_cache(maxsize=4)
def _missing_filters(ffmpeg_bin: str) -> Tuple[str, ...]:
    """Names of the required filters this ffmpeg build lacks (zscale needs libzimg)."""
    try:
        out = subprocess.run(
            [ffmpeg_bin, "-hide_banner", "-filters"], capture_output=True, text=True, timeout=15, check=False
        ).stdout
    except Exception:
        return ("zscale", "tonemap")
    return tuple(f for f in ("zscale", "tonemap", "alimiter") if not re.search(rf"\s{f}\s", out))


def _parse_progress_block(block: Dict[str, str], duration: Optional[float]) -> Optional[Tuple[float, str]]:
    raw = block.get("out_time_us") or block.get("out_time_ms")  # out_time_ms is also microseconds
    if not raw or not raw.lstrip("-").isdigit() or not duration:
        return None
    done = max(0.0, int(raw) / 1_000_000)
    pct = min(99.9, done / duration * 100.0)
    eta = ""
    m = re.match(r"([\d.]+)x", block.get("speed", "").strip())
    if m and float(m.group(1)) > 0:
        eta = _format_eta(max(0.0, (duration - done) / float(m.group(1))))
    return pct, eta


class HdrConverter:
    """Convert an HDR video to SDR (BT.709, 8-bit, x264) in one ffmpeg pass."""

    @classmethod
    def convert(
        cls,
        input_file: Path,
        output_file: Path,
        category: str,
        probe: MediaProbeResult,
        progress_callback: Optional[Callable[[float, str], None]] = None,
        process_handle: Optional[ProcessHandle] = None,
        audio_tracks: Optional[List[int]] = None,
    ) -> ConversionResult:
        original_size = input_file.stat().st_size if input_file.exists() else None

        def fail(msg: str, started: Optional[float] = None) -> ConversionResult:
            return ConversionResult(
                success=False,
                error=msg,
                duration_seconds=(time.time() - started) if started else None,
                original_size=original_size,
            )

        ffmpeg_bin = Config.FFMPEG_BIN
        if shutil.which(ffmpeg_bin) is None:
            return fail(f"ffmpeg not found ('{ffmpeg_bin}')")
        missing = _missing_filters(ffmpeg_bin)
        if missing:
            return fail(f"ffmpeg lacks the filters {', '.join(missing)} (zscale needs a build with libzimg)")
        if probe.dv_profile == 5:
            return fail(
                "Dolby Vision profile 5 has no HDR10 base layer: a plain tone map gives wrong (green/purple) "
                "colours. Convert it by hand."
            )
        if not input_file.exists():
            return fail(f"Input file does not exist: {input_file}")

        preset = VideoConverter.get_preset_for_category(category)
        presets_path = Config.HANDBRAKE_PRESETS_PATH
        video = get_preset_video_params(preset, presets_path)
        audio = get_preset_audio_params(preset, presets_path)

        by_hb = {t.hb_index: t for t in probe.audio_tracks}
        streams = [by_hb[i].stream_index for i in (audio_tracks or []) if i in by_hb]

        crop = detect_crop(input_file, probe, ffmpeg_bin) if video["autocrop"] else None
        cmd = build_hdr_ffmpeg_cmd(
            ffmpeg_bin=ffmpeg_bin,
            input_file=input_file,
            output_file=output_file,
            probe=probe,
            audio_stream_indices=streams,
            video=video,
            audio=audio,
            crop=crop,
            tonemap=Config.VIDEO_HDR_TONEMAP,
        )
        logger.info("HDR -> SDR: %s (crop=%s, tonemap=%s)", input_file.name, crop, Config.VIDEO_HDR_TONEMAP)

        output_file.parent.mkdir(parents=True, exist_ok=True)
        started = time.time()
        try:
            proc = subprocess.Popen(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                universal_newlines=True,
                bufsize=1,
                **platform_ops.session_options(),  # lets ProcessHandle kill/pause the whole group
            )
            if process_handle is not None:
                process_handle.process = proc
            stderr_lines: List[str] = []
            err_thread = threading.Thread(target=_drain_pipe, args=(proc.stderr, stderr_lines), daemon=True)
            err_thread.start()

            block: Dict[str, str] = {}
            for line in proc.stdout:  # type: ignore[union-attr]
                key, _, value = line.strip().partition("=")
                if not key:
                    continue
                block[key] = value
                if key == "progress":
                    if progress_callback:
                        parsed = _parse_progress_block(block, probe.duration_seconds)
                        if parsed:
                            progress_callback(*parsed)
                    block = {}
            proc.wait()
            err_thread.join(timeout=5)
        except Exception as exc:
            output_file.unlink(missing_ok=True)
            return fail(f"HDR conversion failed: {exc}", started)

        if proc.returncode != 0 or not output_file.exists():
            output_file.unlink(missing_ok=True)  # never leave a truncated file behind
            tail = "".join(stderr_lines[-10:]).strip()[:500]
            return fail(f"ffmpeg: {tail or f'exit code {proc.returncode}'}", started)

        # Sanity check: a truncated output must not replace the source
        out_probe = probe_media_file(output_file)
        if probe.duration_seconds and out_probe.duration_seconds is not None:
            if abs(out_probe.duration_seconds - probe.duration_seconds) > max(2.0, probe.duration_seconds * 0.005):
                output_file.unlink(missing_ok=True)
                return fail(
                    f"Output duration {out_probe.duration_seconds:.1f}s differs from source "
                    f"{probe.duration_seconds:.1f}s; output discarded",
                    started,
                )
        return ConversionResult(
            success=True,
            output_path=output_file,
            duration_seconds=time.time() - started,
            original_size=original_size,
        )
