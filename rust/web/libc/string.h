/* What FreeType and libjpeg ask of <string.h>. */
#ifndef LP_STRING_H
#define LP_STRING_H
#include <stddef.h>
void *memchr(const void *block, int byte, size_t size);
int memcmp(const void *a, const void *b, size_t size);
void *memcpy(void *to, const void *from, size_t size);
void *memmove(void *to, const void *from, size_t size);
void *memset(void *block, int byte, size_t size);
char *strcat(char *to, const char *from);
int strcmp(const char *a, const char *b);
char *strcpy(char *to, const char *from);
size_t strlen(const char *text);
int strncmp(const char *a, const char *b, size_t size);
char *strncpy(char *to, const char *from, size_t size);
char *strrchr(const char *text, int byte);
char *strstr(const char *text, const char *part);
#endif
