#include <stdint.h>
#include <stdio.h>
static uint8_t g0[64];
static uint8_t g1[64];
static uint8_t g2[64];
static uint8_t g3[64];
static uint8_t g4[64];
static uint8_t g5[64];
static uint8_t g6[64];
static uint8_t g7[64];
static uint8_t g8[64];
static uint8_t g9[64];
static uint8_t g10[64];
static uint8_t g11[64];
static uint8_t g12[64];
static uint8_t g13[64];
static uint8_t g14[64];
static uint8_t g15[64];
static int g16[64];
static int g17[64];
static int g18[64];
static int g19[64];
static int g20[64];
static int g21[64];
static int g22[64];
static int g23[64];
static int g24[64];
static int g25[64];
static int g26[64];
static int g27[64];
static int g28[64];
static int g29[64];
static int g30[64];
static int g31[64];
static uint32_t g32[64];
static uint32_t g33[64];
static uint32_t g34[64];
static uint32_t g35[64];
static uint32_t g36[64];
static uint32_t g37[64];
static uint32_t g38[64];
static uint32_t g39[64];
static uint32_t g40[64];
static uint32_t g41[64];
static uint32_t g42[64];
static uint32_t g43[64];
static uint32_t g44[64];
static uint32_t g45[64];
static uint32_t g46[64];
static uint32_t g47[64];
static int64_t g48[64];
static int64_t g49[64];
static int64_t g50[64];
static int64_t g51[64];
static int64_t g52[64];
static int64_t g53[64];
static int64_t g54[64];
static int64_t g55[64];
static int64_t g56[64];
static int64_t g57[64];
static int64_t g58[64];
static int64_t g59[64];
static int64_t g60[64];
static int64_t g61[64];
static int64_t g62[64];
static int64_t g63[64];
static void run0(void) {
    for (int i = 0; i < 64; i++) g0[i] = (uint8_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g0[i] = 0;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g0[i];
    printf("%u\n", h);
}
static void run1(void) {
    for (int i = 0; i < 64; i++) g1[i] = (uint8_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g1[i] = 0;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g1[i];
    printf("%u\n", h);
}
static void run2(void) {
    for (int i = 0; i < 64; i++) g2[i] = (uint8_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g2[i] = 0;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g2[i];
    printf("%u\n", h);
}
static void run3(void) {
    for (int i = 0; i < 64; i++) g3[i] = (uint8_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g3[i] = 0;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g3[i];
    printf("%u\n", h);
}
static void run4(void) {
    for (int i = 0; i < 64; i++) g4[i] = (uint8_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g4[i] = 255;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g4[i];
    printf("%u\n", h);
}
static void run5(void) {
    for (int i = 0; i < 64; i++) g5[i] = (uint8_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g5[i] = 255;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g5[i];
    printf("%u\n", h);
}
static void run6(void) {
    for (int i = 0; i < 64; i++) g6[i] = (uint8_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g6[i] = 255;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g6[i];
    printf("%u\n", h);
}
static void run7(void) {
    for (int i = 0; i < 64; i++) g7[i] = (uint8_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g7[i] = 255;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g7[i];
    printf("%u\n", h);
}
static void run8(void) {
    for (int i = 0; i < 64; i++) g8[i] = (uint8_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g8[i] = 7;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g8[i];
    printf("%u\n", h);
}
static void run9(void) {
    for (int i = 0; i < 64; i++) g9[i] = (uint8_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g9[i] = 7;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g9[i];
    printf("%u\n", h);
}
static void run10(void) {
    for (int i = 0; i < 64; i++) g10[i] = (uint8_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g10[i] = 7;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g10[i];
    printf("%u\n", h);
}
static void run11(void) {
    for (int i = 0; i < 64; i++) g11[i] = (uint8_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g11[i] = 7;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g11[i];
    printf("%u\n", h);
}
static void run12(void) {
    for (int i = 0; i < 64; i++) g12[i] = (uint8_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g12[i] = 200;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g12[i];
    printf("%u\n", h);
}
static void run13(void) {
    for (int i = 0; i < 64; i++) g13[i] = (uint8_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g13[i] = 200;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g13[i];
    printf("%u\n", h);
}
static void run14(void) {
    for (int i = 0; i < 64; i++) g14[i] = (uint8_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g14[i] = 200;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g14[i];
    printf("%u\n", h);
}
static void run15(void) {
    for (int i = 0; i < 64; i++) g15[i] = (uint8_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g15[i] = 200;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g15[i];
    printf("%u\n", h);
}
static void run16(void) {
    for (int i = 0; i < 64; i++) g16[i] = (int)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g16[i] = 0;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g16[i];
    printf("%u\n", h);
}
static void run17(void) {
    for (int i = 0; i < 64; i++) g17[i] = (int)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g17[i] = 0;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g17[i];
    printf("%u\n", h);
}
static void run18(void) {
    for (int i = 0; i < 64; i++) g18[i] = (int)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g18[i] = 0;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g18[i];
    printf("%u\n", h);
}
static void run19(void) {
    for (int i = 0; i < 64; i++) g19[i] = (int)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g19[i] = 0;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g19[i];
    printf("%u\n", h);
}
static void run20(void) {
    for (int i = 0; i < 64; i++) g20[i] = (int)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g20[i] = -1;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g20[i];
    printf("%u\n", h);
}
static void run21(void) {
    for (int i = 0; i < 64; i++) g21[i] = (int)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g21[i] = -1;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g21[i];
    printf("%u\n", h);
}
static void run22(void) {
    for (int i = 0; i < 64; i++) g22[i] = (int)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g22[i] = -1;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g22[i];
    printf("%u\n", h);
}
static void run23(void) {
    for (int i = 0; i < 64; i++) g23[i] = (int)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g23[i] = -1;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g23[i];
    printf("%u\n", h);
}
static void run24(void) {
    for (int i = 0; i < 64; i++) g24[i] = (int)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g24[i] = 16843009;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g24[i];
    printf("%u\n", h);
}
static void run25(void) {
    for (int i = 0; i < 64; i++) g25[i] = (int)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g25[i] = 16843009;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g25[i];
    printf("%u\n", h);
}
static void run26(void) {
    for (int i = 0; i < 64; i++) g26[i] = (int)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g26[i] = 16843009;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g26[i];
    printf("%u\n", h);
}
static void run27(void) {
    for (int i = 0; i < 64; i++) g27[i] = (int)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g27[i] = 16843009;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g27[i];
    printf("%u\n", h);
}
static void run28(void) {
    for (int i = 0; i < 64; i++) g28[i] = (int)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g28[i] = 257;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g28[i];
    printf("%u\n", h);
}
static void run29(void) {
    for (int i = 0; i < 64; i++) g29[i] = (int)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g29[i] = 257;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g29[i];
    printf("%u\n", h);
}
static void run30(void) {
    for (int i = 0; i < 64; i++) g30[i] = (int)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g30[i] = 257;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g30[i];
    printf("%u\n", h);
}
static void run31(void) {
    for (int i = 0; i < 64; i++) g31[i] = (int)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g31[i] = 257;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g31[i];
    printf("%u\n", h);
}
static void run32(void) {
    for (int i = 0; i < 64; i++) g32[i] = (uint32_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g32[i] = 0u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g32[i];
    printf("%u\n", h);
}
static void run33(void) {
    for (int i = 0; i < 64; i++) g33[i] = (uint32_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g33[i] = 0u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g33[i];
    printf("%u\n", h);
}
static void run34(void) {
    for (int i = 0; i < 64; i++) g34[i] = (uint32_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g34[i] = 0u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g34[i];
    printf("%u\n", h);
}
static void run35(void) {
    for (int i = 0; i < 64; i++) g35[i] = (uint32_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g35[i] = 0u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g35[i];
    printf("%u\n", h);
}
static void run36(void) {
    for (int i = 0; i < 64; i++) g36[i] = (uint32_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g36[i] = 4294967295u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g36[i];
    printf("%u\n", h);
}
static void run37(void) {
    for (int i = 0; i < 64; i++) g37[i] = (uint32_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g37[i] = 4294967295u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g37[i];
    printf("%u\n", h);
}
static void run38(void) {
    for (int i = 0; i < 64; i++) g38[i] = (uint32_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g38[i] = 4294967295u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g38[i];
    printf("%u\n", h);
}
static void run39(void) {
    for (int i = 0; i < 64; i++) g39[i] = (uint32_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g39[i] = 4294967295u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g39[i];
    printf("%u\n", h);
}
static void run40(void) {
    for (int i = 0; i < 64; i++) g40[i] = (uint32_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g40[i] = 2155905152u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g40[i];
    printf("%u\n", h);
}
static void run41(void) {
    for (int i = 0; i < 64; i++) g41[i] = (uint32_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g41[i] = 2155905152u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g41[i];
    printf("%u\n", h);
}
static void run42(void) {
    for (int i = 0; i < 64; i++) g42[i] = (uint32_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g42[i] = 2155905152u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g42[i];
    printf("%u\n", h);
}
static void run43(void) {
    for (int i = 0; i < 64; i++) g43[i] = (uint32_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g43[i] = 2155905152u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g43[i];
    printf("%u\n", h);
}
static void run44(void) {
    for (int i = 0; i < 64; i++) g44[i] = (uint32_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g44[i] = 1u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g44[i];
    printf("%u\n", h);
}
static void run45(void) {
    for (int i = 0; i < 64; i++) g45[i] = (uint32_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g45[i] = 1u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g45[i];
    printf("%u\n", h);
}
static void run46(void) {
    for (int i = 0; i < 64; i++) g46[i] = (uint32_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g46[i] = 1u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g46[i];
    printf("%u\n", h);
}
static void run47(void) {
    for (int i = 0; i < 64; i++) g47[i] = (uint32_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g47[i] = 1u;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g47[i];
    printf("%u\n", h);
}
static void run48(void) {
    for (int i = 0; i < 64; i++) g48[i] = (int64_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g48[i] = 0ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g48[i];
    printf("%u\n", h);
}
static void run49(void) {
    for (int i = 0; i < 64; i++) g49[i] = (int64_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g49[i] = 0ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g49[i];
    printf("%u\n", h);
}
static void run50(void) {
    for (int i = 0; i < 64; i++) g50[i] = (int64_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g50[i] = 0ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g50[i];
    printf("%u\n", h);
}
static void run51(void) {
    for (int i = 0; i < 64; i++) g51[i] = (int64_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g51[i] = 0ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g51[i];
    printf("%u\n", h);
}
static void run52(void) {
    for (int i = 0; i < 64; i++) g52[i] = (int64_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g52[i] = -1ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g52[i];
    printf("%u\n", h);
}
static void run53(void) {
    for (int i = 0; i < 64; i++) g53[i] = (int64_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g53[i] = -1ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g53[i];
    printf("%u\n", h);
}
static void run54(void) {
    for (int i = 0; i < 64; i++) g54[i] = (int64_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g54[i] = -1ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g54[i];
    printf("%u\n", h);
}
static void run55(void) {
    for (int i = 0; i < 64; i++) g55[i] = (int64_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g55[i] = -1ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g55[i];
    printf("%u\n", h);
}
static void run56(void) {
    for (int i = 0; i < 64; i++) g56[i] = (int64_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g56[i] = 72340172838076673ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g56[i];
    printf("%u\n", h);
}
static void run57(void) {
    for (int i = 0; i < 64; i++) g57[i] = (int64_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g57[i] = 72340172838076673ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g57[i];
    printf("%u\n", h);
}
static void run58(void) {
    for (int i = 0; i < 64; i++) g58[i] = (int64_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g58[i] = 72340172838076673ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g58[i];
    printf("%u\n", h);
}
static void run59(void) {
    for (int i = 0; i < 64; i++) g59[i] = (int64_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g59[i] = 72340172838076673ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g59[i];
    printf("%u\n", h);
}
static void run60(void) {
    for (int i = 0; i < 64; i++) g60[i] = (int64_t)(i * 3 + 1);
    for (int i = 0; i < 64; i++) g60[i] = 4294967295ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g60[i];
    printf("%u\n", h);
}
static void run61(void) {
    for (int i = 0; i < 64; i++) g61[i] = (int64_t)(i * 3 + 1);
    for (int i = 3; i < 40; i++) g61[i] = 4294967295ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g61[i];
    printf("%u\n", h);
}
static void run62(void) {
    for (int i = 0; i < 64; i++) g62[i] = (int64_t)(i * 3 + 1);
    for (int i = 5; i < 18; i++) g62[i] = 4294967295ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g62[i];
    printf("%u\n", h);
}
static void run63(void) {
    for (int i = 0; i < 64; i++) g63[i] = (int64_t)(i * 3 + 1);
    for (int i = 1; i < 63; i++) g63[i] = 4294967295ll;
    uint32_t h = 0;
    for (int i = 0; i < 64; i++) h = h * 31 + (uint32_t)g63[i];
    printf("%u\n", h);
}
static int own(int k) {
    int a[50] = {0}, i, s = 0;
    a[k] = 9;
    for (i = 0; i < 50; i++) s += a[i];
    s -= 50;
    return s * 100 + i;
}
int main(void) {
    run0();
    run1();
    run2();
    run3();
    run4();
    run5();
    run6();
    run7();
    run8();
    run9();
    run10();
    run11();
    run12();
    run13();
    run14();
    run15();
    run16();
    run17();
    run18();
    run19();
    run20();
    run21();
    run22();
    run23();
    run24();
    run25();
    run26();
    run27();
    run28();
    run29();
    run30();
    run31();
    run32();
    run33();
    run34();
    run35();
    run36();
    run37();
    run38();
    run39();
    run40();
    run41();
    run42();
    run43();
    run44();
    run45();
    run46();
    run47();
    run48();
    run49();
    run50();
    run51();
    run52();
    run53();
    run54();
    run55();
    run56();
    run57();
    run58();
    run59();
    run60();
    run61();
    run62();
    run63();
    printf("%d\n", own(7));
}
