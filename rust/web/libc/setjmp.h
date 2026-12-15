/* setjmp without a way back: FreeType 2.14 jumps only out of a font's table that does not
   hold (its validators), and the website's fonts are the app's own. A jump that would be
   made stops the program instead. */
#ifndef LP_SETJMP_H
#define LP_SETJMP_H
typedef int jmp_buf[1];
#define setjmp(buffer) ((void)(buffer), 0)
#define longjmp(buffer, value) __builtin_trap()
#endif
