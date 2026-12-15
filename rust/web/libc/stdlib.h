/* What FreeType and libjpeg ask of <stdlib.h>, as the C library of the WASI target has it
   (the Rust toolchain's own: no headers come with it). */
#ifndef LP_STDLIB_H
#define LP_STDLIB_H
#include <stddef.h>
void *malloc(size_t size);
void *calloc(size_t count, size_t size);
void *realloc(void *block, size_t size);
void free(void *block);
void qsort(void *base, size_t count, size_t size, int (*compare)(const void *, const void *));
long strtol(const char *text, char **end, int base);
char *getenv(const char *name);
_Noreturn void abort(void);
_Noreturn void exit(int status);
#endif
