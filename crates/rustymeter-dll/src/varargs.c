#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdarg.h>
#include <stdio.h>

extern void __stdcall RmLog(void* rm, int level, const wchar_t* message);

void RmLogF(void* rm, int level, const wchar_t* format, ...)
{
    if (!format) return;
    wchar_t buffer[4096];
    va_list args;
    va_start(args, format);
    _vsnwprintf_s(buffer, sizeof(buffer) / sizeof(buffer[0]), _TRUNCATE, format, args);
    va_end(args);
    RmLog(rm, level, buffer);
}
