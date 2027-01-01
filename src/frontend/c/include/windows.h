#pragma once
#define __SURF_WINDOWS_H
#include <stddef.h>
#include <stdarg.h>
#include <string.h>
#ifdef _WIN32
#define WINAPI
#define CALLBACK
#define APIENTRY
#define CONST const
#define VOID void
#define TRUE 1
#define FALSE 0
typedef int BOOL;
typedef unsigned char BYTE;
typedef unsigned char UCHAR;
typedef unsigned char BOOLEAN;
typedef unsigned short WORD;
typedef unsigned short USHORT;
typedef short SHORT;
typedef unsigned long DWORD;
typedef int INT;
typedef unsigned int UINT;
typedef long LONG;
typedef unsigned long ULONG;
typedef long long LONGLONG;
typedef unsigned long long ULONGLONG;
typedef unsigned long long DWORD64;
typedef unsigned long long DWORD_PTR;
typedef unsigned long long ULONG_PTR;
typedef long long LONG_PTR;
typedef long long INT_PTR;
typedef unsigned long long UINT_PTR;
typedef unsigned long long SIZE_T;
typedef long long SSIZE_T;
typedef long HRESULT;
typedef float FLOAT;
typedef char CHAR;
typedef wchar_t WCHAR;
typedef void *PVOID;
typedef void *LPVOID;
typedef const void *LPCVOID;
typedef char *LPSTR;
typedef char *PSTR;
typedef const char *LPCSTR;
typedef WCHAR *LPWSTR;
typedef WCHAR *PWSTR;
typedef const WCHAR *LPCWSTR;
typedef const WCHAR *PCWSTR;
typedef const char *PCSTR;
typedef UINT *LPUINT;
typedef BOOL *LPBOOL;
typedef BYTE *LPBYTE;
typedef DWORD *LPDWORD;
typedef DWORD *PDWORD;
typedef LONG *PLONG;
typedef void *HANDLE;
typedef HANDLE *PHANDLE;
typedef HANDLE *LPHANDLE;
typedef HANDLE HMODULE;
typedef HANDLE HINSTANCE;
typedef HANDLE HWND;
typedef HANDLE HLOCAL;
typedef HANDLE HGLOBAL;
typedef long long (*FARPROC)(void);
typedef union _LARGE_INTEGER {
    struct { DWORD LowPart; LONG HighPart; };
    struct { DWORD LowPart; LONG HighPart; } u;
    LONGLONG QuadPart;
} LARGE_INTEGER, *PLARGE_INTEGER;
typedef union _ULARGE_INTEGER {
    struct { DWORD LowPart; DWORD HighPart; };
    struct { DWORD LowPart; DWORD HighPart; } u;
    ULONGLONG QuadPart;
} ULARGE_INTEGER, *PULARGE_INTEGER;
typedef struct _FILETIME { DWORD dwLowDateTime; DWORD dwHighDateTime; } FILETIME, *PFILETIME, *LPFILETIME;
typedef struct _SYSTEMTIME { WORD wYear, wMonth, wDayOfWeek, wDay, wHour, wMinute, wSecond, wMilliseconds; } SYSTEMTIME, *PSYSTEMTIME, *LPSYSTEMTIME;
typedef struct _SECURITY_ATTRIBUTES { DWORD nLength; LPVOID lpSecurityDescriptor; BOOL bInheritHandle; } SECURITY_ATTRIBUTES, *PSECURITY_ATTRIBUTES, *LPSECURITY_ATTRIBUTES;
typedef struct _OVERLAPPED {
    ULONG_PTR Internal;
    ULONG_PTR InternalHigh;
    union {
        struct { DWORD Offset; DWORD OffsetHigh; };
        PVOID Pointer;
    };
    HANDLE hEvent;
} OVERLAPPED, *LPOVERLAPPED;
typedef struct _SYSTEM_INFO {
    union {
        DWORD dwOemId;
        struct { WORD wProcessorArchitecture; WORD wReserved; };
    };
    DWORD dwPageSize;
    LPVOID lpMinimumApplicationAddress;
    LPVOID lpMaximumApplicationAddress;
    DWORD_PTR dwActiveProcessorMask;
    DWORD dwNumberOfProcessors;
    DWORD dwProcessorType;
    DWORD dwAllocationGranularity;
    WORD wProcessorLevel;
    WORD wProcessorRevision;
} SYSTEM_INFO, *LPSYSTEM_INFO;
typedef struct _RTL_CRITICAL_SECTION {
    void *DebugInfo;
    LONG LockCount;
    LONG RecursionCount;
    HANDLE OwningThread;
    HANDLE LockSemaphore;
    ULONG_PTR SpinCount;
} CRITICAL_SECTION, *LPCRITICAL_SECTION;
typedef struct { PVOID Ptr; } SRWLOCK, *PSRWLOCK;
typedef struct { PVOID Ptr; } CONDITION_VARIABLE, *PCONDITION_VARIABLE;
typedef struct _COORD { SHORT X, Y; } COORD;
typedef struct _SMALL_RECT { SHORT Left, Top, Right, Bottom; } SMALL_RECT;
typedef struct _CONSOLE_SCREEN_BUFFER_INFO { COORD dwSize; COORD dwCursorPosition; WORD wAttributes; SMALL_RECT srWindow; COORD dwMaximumWindowSize; } CONSOLE_SCREEN_BUFFER_INFO;
typedef DWORD (*LPTHREAD_START_ROUTINE)(LPVOID);
#define INVALID_HANDLE_VALUE ((HANDLE)(LONG_PTR)-1)
#define INVALID_FILE_ATTRIBUTES ((DWORD)-1)
#define INVALID_FILE_SIZE ((DWORD)0xFFFFFFFF)
#define INVALID_SET_FILE_POINTER ((DWORD)-1)
#define INFINITE 0xFFFFFFFF
#define WAIT_OBJECT_0 0
#define WAIT_TIMEOUT 258
#define WAIT_IO_COMPLETION 192
#define WAIT_FAILED ((DWORD)0xFFFFFFFF)
#define MAX_PATH 260
#define STD_INPUT_HANDLE ((DWORD)-10)
#define STD_OUTPUT_HANDLE ((DWORD)-11)
#define STD_ERROR_HANDLE ((DWORD)-12)
#define ENABLE_PROCESSED_INPUT 0x0001
#define ENABLE_LINE_INPUT 0x0002
#define ENABLE_ECHO_INPUT 0x0004
#define ENABLE_VIRTUAL_TERMINAL_PROCESSING 0x0004
#define CP_ACP 0
#define CP_OEMCP 1
#define CP_UTF8 65001
#define GENERIC_READ 0x80000000
#define GENERIC_WRITE 0x40000000
#define FILE_SHARE_READ 1
#define FILE_SHARE_WRITE 2
#define FILE_SHARE_DELETE 4
#define CREATE_NEW 1
#define CREATE_ALWAYS 2
#define OPEN_EXISTING 3
#define OPEN_ALWAYS 4
#define TRUNCATE_EXISTING 5
#define FILE_BEGIN 0
#define FILE_CURRENT 1
#define FILE_END 2
#define MEM_COMMIT 0x1000
#define MEM_RESERVE 0x2000
#define MEM_RELEASE 0x8000
#define PAGE_READONLY 2
#define PAGE_READWRITE 4
#define PAGE_NOACCESS 0x01
#define PAGE_WRITECOPY 0x08
#define PAGE_EXECUTE 0x10
#define PAGE_EXECUTE_READ 0x20
#define PAGE_EXECUTE_READWRITE 0x40
#define PAGE_EXECUTE_WRITECOPY 0x80
#define PAGE_GUARD 0x100
#define PAGE_NOCACHE 0x200
#define PAGE_WRITECOMBINE 0x400
#define MEM_DECOMMIT 0x4000
#define MEM_RESET 0x80000
#define MEM_TOP_DOWN 0x100000
#define FILE_MAP_WRITE 2
#define FILE_MAP_READ 4
#define FILE_ATTRIBUTE_READONLY 0x1
#define FILE_ATTRIBUTE_HIDDEN 0x2
#define FILE_ATTRIBUTE_SYSTEM 0x4
#define FILE_ATTRIBUTE_DIRECTORY 0x10
#define FILE_ATTRIBUTE_ARCHIVE 0x20
#define FILE_ATTRIBUTE_NORMAL 0x80
#define FILE_ATTRIBUTE_TEMPORARY 0x100
#define FILE_ATTRIBUTE_REPARSE_POINT 0x400
#define FILE_FLAG_WRITE_THROUGH 0x80000000
#define FILE_FLAG_OVERLAPPED 0x40000000
#define FILE_FLAG_NO_BUFFERING 0x20000000
#define FILE_FLAG_RANDOM_ACCESS 0x10000000
#define FILE_FLAG_SEQUENTIAL_SCAN 0x08000000
#define FILE_FLAG_DELETE_ON_CLOSE 0x04000000
#define FILE_FLAG_BACKUP_SEMANTICS 0x02000000
#define LOCKFILE_FAIL_IMMEDIATELY 1
#define LOCKFILE_EXCLUSIVE_LOCK 2
#define FORMAT_MESSAGE_ALLOCATE_BUFFER 0x100
#define FORMAT_MESSAGE_IGNORE_INSERTS 0x200
#define FORMAT_MESSAGE_FROM_SYSTEM 0x1000
#define HEAP_NO_SERIALIZE 1
#define HEAP_ZERO_MEMORY 8
#define DRIVE_REMOTE 4
#define ERROR_SUCCESS 0L
#define NO_ERROR 0L
#define ERROR_FILE_NOT_FOUND 2L
#define ERROR_PATH_NOT_FOUND 3L
#define ERROR_ACCESS_DENIED 5L
#define ERROR_INVALID_HANDLE 6L
#define ERROR_NOT_ENOUGH_MEMORY 8L
#define ERROR_NO_MORE_FILES 18L
#define ERROR_SHARING_VIOLATION 32L
#define ERROR_LOCK_VIOLATION 33L
#define ERROR_HANDLE_EOF 38L
#define ERROR_HANDLE_DISK_FULL 39L
#define ERROR_DEV_NOT_EXIST 55L
#define ERROR_NETNAME_DELETED 64L
#define ERROR_INVALID_PARAMETER 87L
#define ERROR_DISK_FULL 112L
#define ERROR_SEM_TIMEOUT 121L
#define ERROR_NOT_LOCKED 158L
#define ERROR_ALREADY_EXISTS 183L
#define ERROR_IO_PENDING 997L
#define ERROR_USER_MAPPED_FILE 1224L
#define ERROR_NETWORK_UNREACHABLE 1231L
#define FAILED(result) ((HRESULT)(result) < 0)
#define SUCCEEDED(result) ((HRESULT)(result) >= 0)
#define _ReadWriteBarrier() ((void)0)
typedef enum _GET_FILEEX_INFO_LEVELS { GetFileExInfoStandard, GetFileExMaxInfoLevel } GET_FILEEX_INFO_LEVELS;
typedef struct _WIN32_FILE_ATTRIBUTE_DATA {
    DWORD dwFileAttributes;
    FILETIME ftCreationTime, ftLastAccessTime, ftLastWriteTime;
    DWORD nFileSizeHigh, nFileSizeLow;
} WIN32_FILE_ATTRIBUTE_DATA, *LPWIN32_FILE_ATTRIBUTE_DATA;
typedef struct _WIN32_FIND_DATAA {
    DWORD dwFileAttributes;
    FILETIME ftCreationTime, ftLastAccessTime, ftLastWriteTime;
    DWORD nFileSizeHigh, nFileSizeLow, dwReserved0, dwReserved1;
    CHAR cFileName[MAX_PATH], cAlternateFileName[14];
} WIN32_FIND_DATAA, *LPWIN32_FIND_DATAA;
typedef struct _WIN32_FIND_DATAW {
    DWORD dwFileAttributes;
    FILETIME ftCreationTime, ftLastAccessTime, ftLastWriteTime;
    DWORD nFileSizeHigh, nFileSizeLow, dwReserved0, dwReserved1;
    WCHAR cFileName[MAX_PATH], cAlternateFileName[14];
} WIN32_FIND_DATAW, *LPWIN32_FIND_DATAW;
typedef BOOL (*PHANDLER_ROUTINE)(DWORD);
DWORD GetLastError(void);
void SetLastError(DWORD error);
HANDLE GetStdHandle(DWORD which);
BOOL GetConsoleMode(HANDLE console, LPDWORD mode);
BOOL SetConsoleMode(HANDLE console, DWORD mode);
UINT GetConsoleOutputCP(void);
BOOL SetConsoleOutputCP(UINT page);
UINT GetConsoleCP(void);
BOOL SetConsoleCP(UINT page);
BOOL GetConsoleScreenBufferInfo(HANDLE console, CONSOLE_SCREEN_BUFFER_INFO *info);
BOOL SetConsoleCursorPosition(HANDLE console, COORD at);
BOOL SetConsoleTextAttribute(HANDLE console, WORD how);
HANDLE CreateFileA(LPCSTR name, DWORD access, DWORD share, LPSECURITY_ATTRIBUTES security, DWORD how, DWORD flags, HANDLE like);
HANDLE CreateFileW(LPCWSTR name, DWORD access, DWORD share, LPSECURITY_ATTRIBUTES security, DWORD how, DWORD flags, HANDLE like);
BOOL ReadFile(HANDLE file, LPVOID to, DWORD size, LPDWORD done, LPOVERLAPPED at);
BOOL WriteFile(HANDLE file, LPCVOID from, DWORD size, LPDWORD done, LPOVERLAPPED at);
BOOL CloseHandle(HANDLE it);
BOOL CancelIo(HANDLE file);
BOOL AreFileApisANSI(void);
BOOL SetEndOfFile(HANDLE file);
DWORD SetFilePointer(HANDLE file, LONG to, PLONG high, DWORD from);
BOOL SetFilePointerEx(HANDLE file, LARGE_INTEGER to, PLARGE_INTEGER at, DWORD from);
BOOL LockFileEx(HANDLE file, DWORD flags, DWORD reserved, DWORD low, DWORD high, LPOVERLAPPED at);
BOOL UnlockFileEx(HANDLE file, DWORD reserved, DWORD low, DWORD high, LPOVERLAPPED at);
BOOL DeleteFileA(LPCSTR name);
BOOL DeleteFileW(LPCWSTR name);
BOOL MoveFileExW(LPCWSTR from, LPCWSTR to, DWORD flags);
BOOL CreateDirectoryA(LPCSTR name, LPSECURITY_ATTRIBUTES security);
BOOL CreateDirectoryW(LPCWSTR name, LPSECURITY_ATTRIBUTES security);
BOOL RemoveDirectoryW(LPCWSTR name);
DWORD GetFileAttributesA(LPCSTR name);
DWORD GetFileAttributesW(LPCWSTR name);
BOOL GetFileAttributesExA(LPCSTR name, GET_FILEEX_INFO_LEVELS level, LPVOID to);
BOOL GetFileAttributesExW(LPCWSTR name, GET_FILEEX_INFO_LEVELS level, LPVOID to);
BOOL SetFileAttributesW(LPCWSTR name, DWORD attributes);
BOOL GetFileTime(HANDLE file, LPFILETIME created, LPFILETIME read, LPFILETIME written);
BOOL SetFileTime(HANDLE file, const FILETIME *created, const FILETIME *read, const FILETIME *written);
BOOL FileTimeToSystemTime(const FILETIME *from, LPSYSTEMTIME to);
BOOL SystemTimeToFileTime(const SYSTEMTIME *from, LPFILETIME to);
BOOL FileTimeToLocalFileTime(const FILETIME *from, LPFILETIME to);
HANDLE FindFirstFileA(LPCSTR name, LPWIN32_FIND_DATAA to);
HANDLE FindFirstFileW(LPCWSTR name, LPWIN32_FIND_DATAW to);
BOOL FindNextFileA(HANDLE find, LPWIN32_FIND_DATAA to);
BOOL FindNextFileW(HANDLE find, LPWIN32_FIND_DATAW to);
BOOL FindClose(HANDLE find);
DWORD GetFullPathNameA(LPCSTR name, DWORD size, LPSTR to, LPSTR *file);
DWORD GetFullPathNameW(LPCWSTR name, DWORD size, LPWSTR to, LPWSTR *file);
DWORD GetTempPathW(DWORD size, LPWSTR to);
DWORD GetCurrentDirectoryA(DWORD size, LPSTR to);
DWORD GetCurrentDirectoryW(DWORD size, LPWSTR to);
UINT GetDriveTypeW(LPCWSTR name);
DWORD GetModuleFileNameA(HMODULE module, LPSTR to, DWORD size);
DWORD GetModuleFileNameW(HMODULE module, LPWSTR to, DWORD size);
HANDLE CreateFileMappingA(HANDLE file, LPSECURITY_ATTRIBUTES security, DWORD how, DWORD high, DWORD low, LPCSTR name);
HANDLE CreateFileMappingW(HANDLE file, LPSECURITY_ATTRIBUTES security, DWORD how, DWORD high, DWORD low, LPCWSTR name);
LPVOID MapViewOfFile(HANDLE mapping, DWORD how, DWORD high, DWORD low, SIZE_T size);
BOOL UnmapViewOfFile(LPCVOID at);
BOOL FlushViewOfFile(LPCVOID at, SIZE_T size);
HANDLE CreateEventA(LPSECURITY_ATTRIBUTES security, BOOL manual, BOOL on, LPCSTR name);
HANDLE CreateEventW(LPSECURITY_ATTRIBUTES security, BOOL manual, BOOL on, LPCWSTR name);
BOOL SetEvent(HANDLE event);
BOOL ResetEvent(HANDLE event);
HANDLE CreateMutexW(LPSECURITY_ATTRIBUTES security, BOOL mine, LPCWSTR name);
BOOL ReleaseMutex(HANDLE it);
BOOL GetOverlappedResult(HANDLE file, LPOVERLAPPED at, LPDWORD done, BOOL wait);
HMODULE LoadLibraryA(LPCSTR name);
HMODULE LoadLibraryW(LPCWSTR name);
BOOL FreeLibrary(HMODULE library);
FARPROC GetProcAddress(HMODULE library, LPCSTR name);
HMODULE GetModuleHandleA(LPCSTR name);
HMODULE GetModuleHandleW(LPCWSTR name);
DWORD FormatMessageA(DWORD flags, LPCVOID from, DWORD message, DWORD language, LPSTR to, DWORD size, va_list *values);
DWORD FormatMessageW(DWORD flags, LPCVOID from, DWORD message, DWORD language, LPWSTR to, DWORD size, va_list *values);
HLOCAL LocalFree(HLOCAL it);
void OutputDebugStringA(LPCSTR text);
DWORD GetEnvironmentVariableA(LPCSTR name, LPSTR to, DWORD size);
BOOL SetConsoleCtrlHandler(PHANDLER_ROUTINE handler, BOOL add);
BOOL IsDebuggerPresent(void);
void DebugBreak(void);
BOOL FlushFileBuffers(HANDLE file);
DWORD GetFileSize(HANDLE file, LPDWORD high);
BOOL GetFileSizeEx(HANDLE file, PLARGE_INTEGER size);
void Sleep(DWORD ms);
DWORD GetTickCount(void);
ULONGLONG GetTickCount64(void);
BOOL QueryPerformanceCounter(LARGE_INTEGER *to);
BOOL QueryPerformanceFrequency(LARGE_INTEGER *to);
void GetSystemTime(LPSYSTEMTIME to);
void GetLocalTime(LPSYSTEMTIME to);
void GetSystemTimeAsFileTime(LPFILETIME to);
void GetSystemTimePreciseAsFileTime(LPFILETIME to);
void GetSystemInfo(LPSYSTEM_INFO to);
HANDLE CreateThread(LPSECURITY_ATTRIBUTES security, SIZE_T stack, LPTHREAD_START_ROUTINE start, LPVOID given, DWORD flags, LPDWORD id);
void ExitThread(DWORD code);
DWORD ResumeThread(HANDLE thread);
DWORD SuspendThread(HANDLE thread);
DWORD TlsAlloc(void);
BOOL TlsFree(DWORD index);
LPVOID TlsGetValue(DWORD index);
BOOL TlsSetValue(DWORD index, LPVOID value);
BOOL GetExitCodeThread(HANDLE thread, LPDWORD code);
DWORD WaitForSingleObject(HANDLE it, DWORD ms);
DWORD WaitForSingleObjectEx(HANDLE it, DWORD ms, BOOL alertable);
DWORD SleepEx(DWORD ms, BOOL alertable);
BOOL SwitchToThread(void);
DWORD WaitForMultipleObjects(DWORD count, const HANDLE *them, BOOL all, DWORD ms);
DWORD GetCurrentThreadId(void);
DWORD GetCurrentProcessId(void);
HANDLE GetCurrentThread(void);
HANDLE GetCurrentProcess(void);
void InitializeCriticalSection(LPCRITICAL_SECTION it);
void EnterCriticalSection(LPCRITICAL_SECTION it);
BOOL TryEnterCriticalSection(LPCRITICAL_SECTION it);
void LeaveCriticalSection(LPCRITICAL_SECTION it);
void DeleteCriticalSection(LPCRITICAL_SECTION it);
void InitializeSRWLock(PSRWLOCK it);
void AcquireSRWLockExclusive(PSRWLOCK it);
void ReleaseSRWLockExclusive(PSRWLOCK it);
BOOLEAN TryAcquireSRWLockExclusive(PSRWLOCK it);
void AcquireSRWLockShared(PSRWLOCK it);
void ReleaseSRWLockShared(PSRWLOCK it);
void InitializeConditionVariable(PCONDITION_VARIABLE it);
BOOL SleepConditionVariableSRW(PCONDITION_VARIABLE it, PSRWLOCK lock, DWORD ms, ULONG flags);
void WakeConditionVariable(PCONDITION_VARIABLE it);
void WakeAllConditionVariable(PCONDITION_VARIABLE it);
LPVOID VirtualAlloc(LPVOID at, SIZE_T size, DWORD how, DWORD protection);
BOOL VirtualFree(LPVOID at, SIZE_T size, DWORD how);
HANDLE GetProcessHeap(void);
LPVOID HeapAlloc(HANDLE heap, DWORD flags, SIZE_T size);
LPVOID HeapReAlloc(HANDLE heap, DWORD flags, LPVOID p, SIZE_T size);
BOOL HeapFree(HANDLE heap, DWORD flags, LPVOID p);
HANDLE HeapCreate(DWORD flags, SIZE_T first, SIZE_T most);
BOOL HeapDestroy(HANDLE heap);
SIZE_T HeapSize(HANDLE heap, DWORD flags, LPCVOID p);
SIZE_T HeapCompact(HANDLE heap, DWORD flags);
BOOL HeapValidate(HANDLE heap, DWORD flags, LPCVOID p);
_Noreturn void ExitProcess(UINT code);
int MultiByteToWideChar(UINT page, DWORD flags, LPCSTR from, int size, LPWSTR to, int room);
int WideCharToMultiByte(UINT page, DWORD flags, LPCWSTR from, int size, LPSTR to, int room, LPCSTR other, LPBOOL used);
// (these are the processor's, not functions of Windows')
int __sf_atomic_add(int *at, int n);
int __sf_atomic_swap(int *at, int value);
int __sf_atomic_cas(int *at, int expected, int value);
void __sf_atomic_add64(long long *at, long long *n, long long *old);
void __sf_atomic_swap64(long long *at, long long *value, long long *old);
void __sf_atomic_cas64(long long *at, long long *expected, long long *value, long long *old);
static inline LONG InterlockedExchangeAdd(LONG volatile *at, LONG n) { return __sf_atomic_add((int *)at, n); }
static inline LONG InterlockedIncrement(LONG volatile *at) { return __sf_atomic_add((int *)at, 1) + 1; }
static inline LONG InterlockedDecrement(LONG volatile *at) { return __sf_atomic_add((int *)at, -1) - 1; }
static inline LONG InterlockedExchange(LONG volatile *at, LONG value) { return __sf_atomic_swap((int *)at, value); }
static inline LONG InterlockedCompareExchange(LONG volatile *at, LONG value, LONG expected) { return __sf_atomic_cas((int *)at, expected, value); }
static inline LONGLONG InterlockedExchangeAdd64(LONGLONG volatile *at, LONGLONG n) { LONGLONG old; __sf_atomic_add64((long long *)at, &n, &old); return old; }
static inline LONGLONG InterlockedIncrement64(LONGLONG volatile *at) { return InterlockedExchangeAdd64(at, 1) + 1; }
static inline LONGLONG InterlockedDecrement64(LONGLONG volatile *at) { return InterlockedExchangeAdd64(at, -1) - 1; }
static inline LONGLONG InterlockedExchange64(LONGLONG volatile *at, LONGLONG value) { LONGLONG old; __sf_atomic_swap64((long long *)at, &value, &old); return old; }
static inline LONGLONG InterlockedCompareExchange64(LONGLONG volatile *at, LONGLONG value, LONGLONG expected) { LONGLONG old; __sf_atomic_cas64((long long *)at, &expected, &value, &old); return old; }
static inline PVOID InterlockedExchangePointer(PVOID volatile *at, PVOID value) { return (PVOID)InterlockedExchange64((LONGLONG *)at, (LONGLONG)value); }
static inline PVOID InterlockedCompareExchangePointer(PVOID volatile *at, PVOID value, PVOID expected) { return (PVOID)InterlockedCompareExchange64((LONGLONG *)at, (LONGLONG)value, (LONGLONG)expected); }
#ifdef UNICODE
#define CreateFile CreateFileW
#define DeleteFile DeleteFileW
#define GetFileAttributes GetFileAttributesW
#define GetFullPathName GetFullPathNameW
#define LoadLibrary LoadLibraryW
#define GetModuleHandle GetModuleHandleW
#define GetModuleFileName GetModuleFileNameW
#define FormatMessage FormatMessageW
#define CreateEvent CreateEventW
#define CreateFileMapping CreateFileMappingW
#define CreateDirectory CreateDirectoryW
#define GetCurrentDirectory GetCurrentDirectoryW
#define FindFirstFile FindFirstFileW
#define FindNextFile FindNextFileW
typedef WIN32_FIND_DATAW WIN32_FIND_DATA;
#else
#define CreateFile CreateFileA
#define DeleteFile DeleteFileA
#define GetFileAttributes GetFileAttributesA
#define GetFullPathName GetFullPathNameA
#define LoadLibrary LoadLibraryA
#define GetModuleHandle GetModuleHandleA
#define GetModuleFileName GetModuleFileNameA
#define FormatMessage FormatMessageA
#define CreateEvent CreateEventA
#define CreateFileMapping CreateFileMappingA
#define CreateDirectory CreateDirectoryA
#define GetCurrentDirectory GetCurrentDirectoryA
#define FindFirstFile FindFirstFileA
#define FindNextFile FindNextFileA
typedef WIN32_FIND_DATAA WIN32_FIND_DATA;
#endif
#define ZeroMemory(to, size) memset((to), 0, (size))
#define CopyMemory(to, from, size) memcpy((to), (from), (size))
#endif
