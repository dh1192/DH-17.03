/* In the place of what libjpeg-turbo's decoder calls for a picture of 12 or 16 bits a
   sample. Its own build makes those parts beside the ones for 8 bits; the website's panel
   has only the latter (its pictures, the earth's maps, have 8 bits), so a picture that asked
   for one of these stops the program. */
#define JPEG_INTERNALS
#include "jinclude.h"
#include "jpeglib.h"

#define PART(name) \
  GLOBAL(void) name(j_decompress_ptr cinfo) { (void)cinfo; __builtin_trap(); }
#define CONTROLLER(name) \
  GLOBAL(void) name(j_decompress_ptr cinfo, boolean need_full_buffer) \
  { (void)cinfo; (void)need_full_buffer; __builtin_trap(); }

PART(j12init_1pass_quantizer)
PART(j12init_2pass_quantizer)
PART(j12init_color_deconverter)
PART(j12init_inverse_dct)
PART(j12init_lossless_decompressor)
PART(j12init_merged_upsampler)
PART(j12init_upsampler)
PART(j16init_color_deconverter)
PART(j16init_lossless_decompressor)
PART(j16init_upsampler)
CONTROLLER(j12init_d_coef_controller)
CONTROLLER(j12init_d_diff_controller)
CONTROLLER(j12init_d_main_controller)
CONTROLLER(j12init_d_post_controller)
CONTROLLER(j16init_d_diff_controller)
CONTROLLER(j16init_d_main_controller)
CONTROLLER(j16init_d_post_controller)
