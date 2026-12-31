#pragma once
int _getch(void);
int _kbhit(void);
int _putch(int c);
#define getch _getch
#define kbhit _kbhit
#define putch _putch
