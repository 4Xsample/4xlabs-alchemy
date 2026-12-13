import json
import shutil
import subprocess
from pathlib import Path

import pytest

from src import hdr
from src.audio_tracks import MediaProbeResult, parse_ffprobe_payload
from src.config import Config
from src.converter import ConversionResult, VideoConverter


def _payload(transfer="smpte2084", dv_profile=None, audio=2):
    video = {
        "index": 0,
        "codec_type": "video",
        "codec_name": "hevc",
        "width": 3840,
        "height": 2160,
        "pix_fmt": "yuv420p10le",
        "color_transfer": transfer,
        "color_primaries": "bt2020",
        "color_space": "bt2020nc",
        "color_range": "tv",
    }
    if dv_profile is not None:
        video["side_data_list"] = [{"side_data_type": "DOVI configuration record", "dv_profile": dv_profile}]
    streams = [video]
    for i in range(audio):
        streams.append(
            {
                "index": i + 1,
                "codec_type": "audio",
                "codec_name": "ac3",
                "channels": 6,
                "tags": {"language": "spa" if i == 0 else "eng"},
            }
        )
    return {"streams": streams, "format": {"duration": "7000.5"}}


# --- probe parsing ---------------------------------------------------------

def test_probe_detects_pq_and_hlg():
    assert parse_ffprobe_payload(_payload("smpte2084")).hdr_kind == "pq"
    assert parse_ffprobe_payload(_payload("arib-std-b67")).hdr_kind == "hlg"


def test_probe_sdr_is_not_hdr():
    probe = parse_ffprobe_payload(_payload("bt709"))
    assert probe.hdr_kind is None
    assert parse_ffprobe_payload({"streams": []}).hdr_kind is None


def test_probe_reads_duration_and_dolby_vision_profile():
    probe = parse_ffprobe_payload(_payload(dv_profile=5))
    assert probe.dv_profile == 5
    assert probe.duration_seconds == pytest.approx(7000.5)
    assert probe.color_primaries == "bt2020"


# --- filter / command construction ----------------------------------------

def test_output_size_never_upscales_and_keeps_aspect():
    assert hdr.compute_output_size(3840, 1600, 1920, 1080, False) == (1920, 800)
    assert hdr.compute_output_size(1280, 536, 1920, 1080, False) == (1280, 536)
    assert hdr.compute_output_size(3840, 1600, 1280, 720, False) == (1280, 534)


def test_video_filter_chain_for_pq_and_hlg():
    pq = parse_ffprobe_payload(_payload("smpte2084"))
    chain = hdr.build_video_filter(pq, (1920, 800), crop=(3840, 1600, 0, 280))
    assert chain.startswith("crop=3840:1600:0:280,zscale=tin=smpte2084")
    assert "w=1920:h=800" in chain
    assert "tonemap=tonemap=hable:desat=0" in chain
    assert "zscale=t=bt709:m=bt709:r=limited,format=yuv420p" in chain
    assert chain.endswith("setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv")

    hlg = parse_ffprobe_payload(_payload("arib-std-b67"))
    assert "tin=arib-std-b67" in hdr.build_video_filter(hlg, (1920, 1080))


def test_unknown_tonemapper_falls_back_to_hable():
    probe = parse_ffprobe_payload(_payload())
    assert "tonemap=tonemap=hable" in hdr.build_video_filter(probe, (1920, 1080), tonemap="bt2390;rm -rf")


def test_audio_filter_downmixes_before_gain_and_limits():
    assert hdr.build_audio_filter(3.8, stereo=True) == (
        "aformat=channel_layouts=stereo,volume=3.8dB,alimiter=limit=0.89:level=disabled"
    )
    assert hdr.build_audio_filter(0, stereo=False) == "alimiter=limit=0.89:level=disabled"


def _cmd(audio_streams, **video_over):
    probe = parse_ffprobe_payload(_payload())
    video = hdr.get_preset_video_params("does-not-exist")
    video.update(video_over)
    audio = {"encoder": "av_aac", "bitrate": 160, "mixdown": "stereo", "drc": 1.9, "gain": 3.8}
    return hdr.build_hdr_ffmpeg_cmd(
        ffmpeg_bin="ffmpeg",
        input_file=Path("/in/film.mkv"),
        output_file=Path("/out/film.mkv"),
        probe=probe,
        audio_stream_indices=audio_streams,
        video=video,
        audio=audio,
        crop=None,
    )


def test_command_maps_requested_audio_by_stream_index_in_order():
    cmd = _cmd([2, 1])
    maps = [cmd[i + 1] for i, v in enumerate(cmd) if v == "-map"]
    assert maps == ["0:v:0", "0:2", "0:1"]
    assert cmd[cmd.index("-c:v") + 1] == "libx264"
    assert "nvenc" not in " ".join(cmd)
    assert cmd[cmd.index("-colorspace") + 1] == "bt709"
    assert cmd[cmd.index("-crf") + 1] == "22"


def test_command_defaults_to_first_audio_and_honours_bitrate_mode_and_container():
    cmd = _cmd([], quality_type=1, avg_bitrate=4000, container="matroska")
    assert "0:a:0?" in cmd
    assert cmd[cmd.index("-b:v") + 1] == "4000k"
    assert "-crf" not in cmd
    assert cmd[cmd.index("-f") + 1] == "matroska"
    assert "+faststart" not in cmd


def test_preset_params_are_read_from_handbrake_preset(tmp_path):
    presets = tmp_path / "presets.json"
    presets.write_text(
        json.dumps(
            {
                "PresetList": [
                    {
                        "PresetName": "P",
                        "Folder": False,
                        "FileFormat": "av_mkv",
                        "VideoQualitySlider": 19.0,
                        "VideoPreset": "medium",
                        "VideoProfile": "main",
                        "VideoLevel": "4.0",
                        "PictureWidth": 1280,
                        "PictureHeight": 720,
                        "PictureAutoCrop": False,
                    }
                ]
            }
        )
    )
    params = hdr.get_preset_video_params("P", presets)
    assert (params["rf"], params["x264_preset"], params["profile"], params["level"]) == (19.0, "medium", "main", "4.0")
    assert (params["max_w"], params["max_h"], params["autocrop"], params["container"]) == (1280, 720, False, "matroska")


# --- crop merging -----------------------------------------------------------

def test_merge_crops_takes_union_and_ignores_dark_frame_outliers():
    crops = [(3840, 1600, 0, 280), (3840, 1560, 0, 290), (3840, 200, 0, 900)]  # last one: fooled by a dark frame
    assert hdr.merge_crops(crops, 3840, 2160) == (3840, 1600, 0, 280)


def test_merge_crops_returns_none_without_real_borders():
    assert hdr.merge_crops([(1920, 1080, 0, 0)], 1920, 1080) is None
    assert hdr.merge_crops([(1916, 1076, 2, 2)], 1920, 1080) is None  # below the noise threshold
    assert hdr.merge_crops([], 1920, 1080) is None


# --- dispatch ----------------------------------------------------------------

@pytest.fixture
def video_file(tmp_path):
    f = tmp_path / "film.mkv"
    f.write_bytes(b"x")
    return f


def test_convert_routes_hdr_sources_to_ffmpeg_branch(monkeypatch, video_file, tmp_path):
    monkeypatch.setattr(Config, "VIDEO_HDR_MODE", "tonemap")
    monkeypatch.setattr("src.audio_tracks.probe_media_file", lambda p: parse_ffprobe_payload(_payload()))
    seen = {}

    def fake(cls, input_file, output_file, category, probe, **kw):
        seen["audio_tracks"] = kw["audio_tracks"]
        return ConversionResult(success=True, output_path=output_file)

    monkeypatch.setattr(hdr.HdrConverter, "convert", classmethod(fake))
    res = VideoConverter.convert(video_file, tmp_path / "o.mkv", "radarr", audio_tracks=[2, 1])
    assert res.success and seen["audio_tracks"] == [2, 1]


def test_convert_keeps_handbrake_for_sdr_and_when_disabled(monkeypatch, video_file, tmp_path):
    monkeypatch.setattr(hdr.HdrConverter, "convert", classmethod(lambda *a, **k: pytest.fail("HDR branch used")))
    monkeypatch.setattr(VideoConverter, "is_handbrake_available", staticmethod(lambda: False))

    monkeypatch.setattr(Config, "VIDEO_HDR_MODE", "tonemap")
    monkeypatch.setattr("src.audio_tracks.probe_media_file", lambda p: parse_ffprobe_payload(_payload("bt709")))
    assert "HandBrakeCLI not found" in VideoConverter.convert(video_file, tmp_path / "o.mkv", "radarr").error

    monkeypatch.setattr(Config, "VIDEO_HDR_MODE", "off")
    monkeypatch.setattr("src.audio_tracks.probe_media_file", lambda p: pytest.fail("probe must not run when off"))
    assert "HandBrakeCLI not found" in VideoConverter.convert(video_file, tmp_path / "o.mkv", "radarr").error


def test_dolby_vision_profile_5_is_refused_not_mangled(monkeypatch, video_file, tmp_path):
    monkeypatch.setattr(hdr.shutil, "which", lambda b: "/usr/bin/ffmpeg")
    monkeypatch.setattr(hdr, "_missing_filters", lambda b: ())
    probe = parse_ffprobe_payload(_payload(dv_profile=5))
    res = hdr.HdrConverter.convert(video_file, tmp_path / "o.mkv", "radarr", probe)
    assert not res.success and "Dolby Vision profile 5" in res.error


def test_missing_zscale_gives_clear_error(monkeypatch, video_file, tmp_path):
    monkeypatch.setattr(hdr.shutil, "which", lambda b: "/usr/bin/ffmpeg")
    monkeypatch.setattr(hdr, "_missing_filters", lambda b: ("zscale",))
    res = hdr.HdrConverter.convert(video_file, tmp_path / "o.mkv", "radarr", parse_ffprobe_payload(_payload()))
    assert not res.success and "zscale" in res.error


def test_progress_block_parsing():
    pct, eta = hdr._parse_progress_block({"out_time_us": "50000000", "speed": "2.0x"}, 100.0)
    assert pct == pytest.approx(50.0) and eta == "00h00m25s"
    assert hdr._parse_progress_block({"out_time_us": "N/A"}, 100.0) is None
    assert hdr._parse_progress_block({"out_time_us": "999000000"}, 100.0)[0] == 99.9


# --- integration with a real ffmpeg (skipped when zscale is unavailable) ----

def _ffmpeg_has_zscale() -> bool:
    if shutil.which("ffmpeg") is None:
        return False
    out = subprocess.run(["ffmpeg", "-hide_banner", "-filters"], capture_output=True, text=True).stdout
    return " zscale " in out and " tonemap " in out


@pytest.mark.skipif(not _ffmpeg_has_zscale(), reason="needs ffmpeg with zscale/tonemap")
def test_end_to_end_synthetic_hdr_clip(monkeypatch, tmp_path):
    src = tmp_path / "hdr.mkv"
    subprocess.run(
        [
            "ffmpeg", "-y", "-v", "error",
            "-f", "lavfi", "-i", "testsrc2=s=640x240:r=24000/1001:d=3,format=yuv420p10le",
            "-f", "lavfi", "-i", "sine=f=220:d=3",
            # setparams tags the frames: newer ffmpeg ignores the -color_* output options when the
            # source frames are untagged
            "-vf", "pad=640:360:0:60:black,format=yuv420p10le,"
                   "setparams=color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc:range=tv",
            "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le",
            "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc", "-color_range", "tv",
            "-c:a", "ac3", "-ac", "6", str(src),
        ],
        check=True,
    )
    monkeypatch.setattr(Config, "FFMPEG_BIN", "ffmpeg")
    monkeypatch.setattr(Config, "HANDBRAKE_PRESETS_PATH", tmp_path / "none.json")
    monkeypatch.setattr(Config, "VIDEO_HDR_TONEMAP", "hable")

    from src.audio_tracks import probe_media_file

    probe = probe_media_file(src)
    assert probe.hdr_kind == "pq" and probe.duration_seconds

    out = tmp_path / "out.mp4"
    seen = []
    res = hdr.HdrConverter.convert(src, out, "radarr", probe, progress_callback=lambda p, e: seen.append(p), audio_tracks=[1])
    assert res.success, res.error

    info = json.loads(
        subprocess.run(
            ["ffprobe", "-v", "error", "-print_format", "json", "-show_streams", str(out)],
            capture_output=True, text=True, check=True,
        ).stdout
    )
    v = next(s for s in info["streams"] if s["codec_type"] == "video")
    a = [s for s in info["streams"] if s["codec_type"] == "audio"]
    assert (v["codec_name"], v["pix_fmt"]) == ("h264", "yuv420p")
    assert (v["color_transfer"], v["color_primaries"], v["color_space"], v["color_range"]) == ("bt709",) * 3 + ("tv",)
    assert (v["width"], v["height"]) == (640, 240)  # letterbox bars cropped away
    assert len(a) == 1 and a[0]["codec_name"] == "aac" and a[0]["channels"] == 2


@pytest.mark.skipif(not _ffmpeg_has_zscale(), reason="needs ffmpeg with zscale/tonemap")
def test_failed_encode_leaves_no_partial_output(monkeypatch, tmp_path):
    src = tmp_path / "broken.mkv"
    src.write_bytes(b"not a video")
    monkeypatch.setattr(Config, "FFMPEG_BIN", "ffmpeg")
    monkeypatch.setattr(Config, "HANDBRAKE_PRESETS_PATH", tmp_path / "none.json")
    out = tmp_path / "out.mp4"
    res = hdr.HdrConverter.convert(src, out, "radarr", MediaProbeResult(width=1920, height=1080, color_transfer="smpte2084"))
    assert not res.success and not out.exists()
