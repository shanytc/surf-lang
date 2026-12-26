#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <limits.h>
static void say(const char*s,int base){char*e;long long a=strtoll(s,&e,base);size_t l=strlen(e);unsigned long long b=strtoull(s,&e,base);
printf("%lld %llu %lld %lld %d %d\n",a,b,atoll(s),a==LLONG_MIN?a:llabs(a),(int)l,(int)strlen(e));}
static void longs(void){const char*t[]={"0", " -9000000000 z", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "-9223372036854775809", "18446744073709551615", "18446744073709551616", "-1", "0x1fG", "017", "zz", "", "+5", "-", "99999999999999999999999"};
for(int i=0;i<16;i++){say(t[i],10);say(t[i],0);say(t[i],16);say(t[i],36);}puts("63");}

int main(){char t[40];int rs[]={40,12,5,1,0};for(int r=0;r<5;r++){memset(t,35,40);int n=snprintf(t,rs[r],"%d %s %.2f %lld %u|%c",-7,"ab",2.5,5000000000ll,4000000000u,120);t[39]=0;printf("%d [%s]\n",n,t);}puts("1 -9000000000  z");longs();puts("3000000000 -3000000000 true 1");return 0;}
