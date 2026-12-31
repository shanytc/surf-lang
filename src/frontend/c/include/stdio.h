#pragma once
#define __SURF_STDIO_H
#include <stddef.h>
#include <stdarg.h>
#ifdef _WIN32
typedef struct _iobuf {
    char *_ptr;
    int _cnt;
    char *_base;
    int _flag;
    int _file;
    int _charbuf;
    int _bufsiz;
    char *_tmpfname;
} FILE;
FILE *__iob_func(void);
#define stdin (&__iob_func()[0])
#define stdout (&__iob_func()[1])
#define stderr (&__iob_func()[2])
typedef long long fpos_t;
#define BUFSIZ 512
#define L_tmpnam 16
#define FOPEN_MAX 20
#define FILENAME_MAX 260
#define TMP_MAX 32767
#define _IOFBF 0
#define _IOLBF 64
#define _IONBF 4
int _fileno(FILE *f);
FILE *_fdopen(int fd, const char *mode);
FILE *_popen(const char *command, const char *mode);
int _pclose(FILE *f);
int _fseeki64(FILE *f, long long to, int from);
long long _ftelli64(FILE *f);
int _snprintf(char *to, size_t size, const char *format, ...);
int _vsnprintf(char *to, size_t size, const char *format, va_list args);
FILE *_wfopen(const wchar_t *name, const wchar_t *mode);
int _getc_nolock(FILE *f);
#define fileno _fileno
#define popen _popen
#define pclose _pclose
#else
typedef struct _IO_FILE FILE;
extern FILE *stdin;
extern FILE *stdout;
extern FILE *stderr;
typedef struct { char __room[16]; } fpos_t;
#define BUFSIZ 8192
#define L_tmpnam 20
#define FOPEN_MAX 16
#define FILENAME_MAX 4096
#define TMP_MAX 238328
#define _IOFBF 0
#define _IOLBF 1
#define _IONBF 2
int fileno(FILE *f);
FILE *fdopen(int fd, const char *mode);
FILE *popen(const char *command, const char *mode);
int pclose(FILE *f);
#endif
#define EOF (-1)
#define SEEK_SET 0
#define SEEK_CUR 1
#define SEEK_END 2
int printf(const char *format, ...);
int fprintf(FILE *f, const char *format, ...);
int sprintf(char *to, const char *format, ...);
int snprintf(char *to, size_t size, const char *format, ...);
int vprintf(const char *format, va_list args);
int vfprintf(FILE *f, const char *format, va_list args);
int vsprintf(char *to, const char *format, va_list args);
int vsnprintf(char *to, size_t size, const char *format, va_list args);
int scanf(const char *format, ...);
int fscanf(FILE *f, const char *format, ...);
int sscanf(const char *from, const char *format, ...);
FILE *fopen(const char *name, const char *mode);
FILE *freopen(const char *name, const char *mode, FILE *f);
int fclose(FILE *f);
int fflush(FILE *f);
size_t fread(void *to, size_t size, size_t count, FILE *f);
size_t fwrite(const void *from, size_t size, size_t count, FILE *f);
int fgetc(FILE *f);
int getc(FILE *f);
int getchar(void);
char *fgets(char *to, int size, FILE *f);
int fputc(int c, FILE *f);
int putc(int c, FILE *f);
int putchar(int c);
int fputs(const char *text, FILE *f);
int puts(const char *text);
int ungetc(int c, FILE *f);
int fseek(FILE *f, long to, int from);
long ftell(FILE *f);
void rewind(FILE *f);
int fgetpos(FILE *f, fpos_t *at);
int fsetpos(FILE *f, const fpos_t *at);
void clearerr(FILE *f);
int feof(FILE *f);
int ferror(FILE *f);
void perror(const char *text);
int remove(const char *name);
int rename(const char *from, const char *to);
FILE *tmpfile(void);
char *tmpnam(char *to);
void setbuf(FILE *f, char *buffer);
int setvbuf(FILE *f, char *buffer, int mode, size_t size);
