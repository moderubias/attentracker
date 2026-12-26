#ifndef ATTENTRACKER_H
#define ATTENTRACKER_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
enum ATState {
    ATUnknown=0, ATActiveWorking=1, ATWorking=2, ATPossiblePhoneUse=3,
    ATMultipleFacesPresent=4, ATPossibleConversation=5, ATIdling=6, ATAway=7
};
uint64_t at_create(void);
void at_destroy(uint64_t session);
/* Monotonic offsets from session start. Use -1 for unavailable signals.
   Score and nearby_phone are in [0,1]. Reading is 0 or 1. Errors return -1. */
int32_t at_observe(uint64_t session, int64_t time_ms, int32_t faces, float score,
                   int64_t idle_ms, float nearby_phone, int32_t speech, int32_t reading);
int64_t at_duration_ms(uint64_t session, int64_t time_ms, int32_t state);
#ifdef __cplusplus
}
#endif
#endif
