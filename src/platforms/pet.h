#pragma once
#include <stddef.h>
#include <stdint.h>
// All calls run on the platform's UI thread. The returned names and pixel
// storage are owned by the player. Discard those pointers before pp_stop.
enum { PP_TICK, PP_SELECT, PP_NAP, PP_HOP, PP_WAKE };
void *pp_start(void *layer, uint32_t size);
const char *pp_name(void *player, size_t index);
double pp_frame(void *player, int32_t event, size_t index);
const uint8_t *pp_pixels(void *player);
void pp_stop(void *player);
int pp_run(void);
