// FFmpeg ABI boundary for the fixed Linux/x86-64 experiment, not a general
// decoder.
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/opt.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
  AVFormatContext *out;
  AVCodecContext *enc[3];
  AVFrame *frame[3];
  AVPacket *pkt;
} Mux;

void free_mux(Mux *m) {
  if (!m)
    return;
  for (int i = 0; i < 3; i++) {
    av_frame_free(&m->frame[i]);
    avcodec_free_context(&m->enc[i]);
  }
  av_packet_free(&m->pkt);
  if (m->out) {
    avio_closep(&m->out->pb);
    avformat_free_context(m->out);
  }
  free(m);
}

static int init_track(Mux *m, int i) {
  const AVCodec *codec = avcodec_find_encoder_by_name(i ? "aac" : "libx264");
  if (!codec)
    return -1;
  AVStream *s = avformat_new_stream(m->out, NULL);
  AVCodecContext *e = m->enc[i] = avcodec_alloc_context3(codec);
  AVFrame *f = m->frame[i] = av_frame_alloc();
  if (!s || !e || !f)
    return -1;
  e->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
  if (i == 0) {
    e->width = f->width = 640;
    e->height = f->height = 360;
    e->pix_fmt = AV_PIX_FMT_YUV420P;
    f->format = e->pix_fmt;
    e->time_base = (AVRational){1, 25};
    e->framerate = (AVRational){25, 1};
    e->thread_count = 2;
    if (av_opt_set(e->priv_data, "preset", "medium", 0) < 0 ||
        av_opt_set(e->priv_data, "crf", "23", 0) < 0)
      return -1;
  } else {
    e->sample_fmt = AV_SAMPLE_FMT_FLTP;
    f->format = e->sample_fmt;
    e->sample_rate = f->sample_rate = 48000;
    e->time_base = (AVRational){1, 48000};
    e->bit_rate = 160000;
    av_channel_layout_default(&e->ch_layout, 2);
    if (av_channel_layout_copy(&f->ch_layout, &e->ch_layout) < 0)
      return -1;
    if (av_dict_set(&s->metadata, "language", i == 1 ? "cat" : "spa", 0) < 0)
      return -1;
    f->nb_samples = 1024;
  }
  if (avcodec_open2(e, codec, NULL) < 0 || (i && e->frame_size != 1024))
    return -1;
  s->time_base = e->time_base;
  if (avcodec_parameters_from_context(s->codecpar, e) < 0)
    return -1;
  return av_frame_get_buffer(f, 0);
}

Mux *open_mux(int fd) {
  char path[64];
  snprintf(path, sizeof path, "/proc/self/fd/%d", fd);
  av_log_set_level(AV_LOG_ERROR);
  Mux *m = calloc(1, sizeof *m);
  if (!m)
    return NULL;
  m->pkt = av_packet_alloc();
  if (!m->pkt || avformat_alloc_output_context2(&m->out, NULL, "mp4", NULL) < 0)
    goto fail;
  for (int i = 0; i < 3; i++)
    if (init_track(m, i) < 0)
      goto fail;
  if (avio_open(&m->out->pb, path, AVIO_FLAG_WRITE) < 0 ||
      avformat_write_header(m->out, NULL) < 0)
    goto fail;
  return m;
fail:
  free_mux(m);
  return NULL;
}

static int encode(Mux *m, int i, AVFrame *f) {
  AVCodecContext *e = m->enc[i];
  int rc = avcodec_send_frame(e, f);
  if (rc < 0)
    return rc;
  while ((rc = avcodec_receive_packet(e, m->pkt)) >= 0) {
    AVPacket *p = m->pkt;
    p->stream_index = i;
    if (!i && !p->duration)
      p->duration = 1;
    av_packet_rescale_ts(p, e->time_base, m->out->streams[i]->time_base);
    rc = av_interleaved_write_frame(m->out, p);
    if (rc < 0)
      return rc;
    if (m->out->pb->error < 0)
      return m->out->pb->error;
  }
  return (rc == AVERROR(EAGAIN) || rc == AVERROR_EOF) ? 0 : rc;
}

int push_frame(Mux *m, int i, const unsigned char *data, size_t size,
               int64_t pts) {
  if (i < 0 || i > 2 || size != (i ? 8192 : 345600))
    return -1;
  AVFrame *f = m->frame[i];
  if (av_frame_make_writable(f) < 0)
    return -1;
  f->pts = pts;
  if (!i) {
    for (int plane = 0; plane < 3; plane++) {
      int w = plane ? 320 : 640, h = plane ? 180 : 360;
      for (int y = 0; y < h; y++) {
        memcpy(f->data[plane] + y * f->linesize[plane], data, w);
        data += w;
      }
    }
  } else {
    for (int j = 0; j < 1024; j++)
      for (int ch = 0; ch < 2; ch++)
        memcpy(f->data[ch] + 4 * j, data + 8 * j + 4 * ch, 4);
  }
  return encode(m, i, f);
}

int finish_mux(Mux *m) {
  for (int i = 0; i < 3; i++)
    if (encode(m, i, NULL) < 0)
      return -1;
  if (av_write_trailer(m->out) < 0 || m->out->pb->error < 0)
    return -1;
  return avio_closep(&m->out->pb);
}
