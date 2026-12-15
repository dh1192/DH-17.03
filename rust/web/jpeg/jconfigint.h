/* libjpeg-turbo's jconfigint.h for the website's panel (its build makes one of
   jconfigint.h.in): WebAssembly of 32 bits, none of the processors' own instructions, no
   arithmetic coding (no picture of the website's has it). */
#ifndef LP_JCONFIGINT_H
#define LP_JCONFIGINT_H
#define BUILD "web"
#define HIDDEN __attribute__((visibility("hidden")))
#define INLINE inline __attribute__((always_inline))
#define THREAD_LOCAL
#define PACKAGE_NAME "libjpeg-turbo"
#define VERSION "3.2.0"
#define SIZEOF_SIZE_T 4
#define HAVE_BUILTIN_CTZL
#define FALLTHROUGH __attribute__((fallthrough));
#ifndef BITS_IN_JSAMPLE
#define BITS_IN_JSAMPLE 8
#endif
#undef C_ARITH_CODING_SUPPORTED
#undef D_ARITH_CODING_SUPPORTED
#undef WITH_SIMD
#endif
