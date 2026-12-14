/* Separate process: keep native disc parsing out of the web server. */
#include <libbluray/bluray.h>
#include <stdio.h>
#include <inttypes.h>
#include <string.h>

static void stream(const BLURAY_STREAM_INFO *s) {
    char lang[4] = "und";
    if (strspn((const char[4]){s->lang[0],s->lang[1],s->lang[2],0}, "abcdefghijklmnopqrstuvwxyz")==3)
        memcpy(lang,s->lang,3);
    printf("{\"pid\":%u,\"language\":\"%s\",\"coding\":%u,\"format\":%u,\"rate\":%u,\"hdr\":%u,\"sub\":%u}",s->pid,lang,s->coding_type,s->format,s->rate,s->dynamic_range_type,s->subpath_id);
}
int main(int argc, char **argv) {
    if (argc!=2) return 1;
    BLURAY *b=bd_open(argv[1],NULL);
    if (!b) return 1;
    uint32_t n=bd_get_titles(b,0,0);
    printf("[");
    for (uint32_t i=0;i<n;++i) {
        BLURAY_TITLE_INFO *t=bd_get_title_info(b,i,0);
        if (!t) return 1;
        printf("%s{\"playlist\":%u,\"ticks\":%" PRIu64 ",\"angles\":%u,\"chapters\":[",i?",":"",t->playlist,t->duration,t->angle_count);
        for (uint32_t j=0;j<t->chapter_count;j++)
            printf("%s[%" PRIu64 ",%" PRIu64 "]",j?",":"",t->chapters[j].start,t->chapters[j].duration);
        printf("],\"clips\":[");
        for (uint32_t j=0;j<t->clip_count;j++) {
            BLURAY_CLIP_INFO *c=t->clips+j;
            printf("%s{\"time\":[",j?",":"");
            for(int k=0;k<5;k++) printf("%u,",(unsigned char)c->clip_id[k]);
            printf("%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%u],\"video\":",c->start_time,c->in_time,c->out_time,c->pkt_count);
            const BLURAY_STREAM_INFO *base = c->video_streams;
            const int dual = c->dv_stream_count == 1 && c->video_stream_count == 1 &&
                base->coding_type == BLURAY_STREAM_TYPE_VIDEO_HEVC &&
                base->dynamic_range_type == BLURAY_DYNAMIC_RANGE_HDR10 &&
                base->pid != c->dv_streams[0].pid;
            if(c->video_stream_count == 1 && !c->still_mode && (!c->dv_stream_count || dual))
                stream(base);
            else printf("null");
            if(dual) printf(",\"dv_pid\":%u", c->dv_streams[0].pid);
            printf(",\"audio\":[");
            for(int k=0;k<c->audio_stream_count;k++) {
                if(k) printf(",");
                stream(c->audio_streams+k);
            }
            printf("]}");
        }
        printf("]}");
        bd_free_title_info(t);
    }
    puts("]");
    bd_close(b);
    return n?0:1;
}
