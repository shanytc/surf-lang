# Benchmarks

Two comparisons, each made by a script in this repository, so you can repeat them on your own
machine: Surf against [gcc, MSVC, Rust, FTLC, Zig and Blood](#surf-against-six-compilers), and
[larger programs against gcc](#programs-written-twice-surf-and-gcc-compared) at every optimization level.

## Surf against six compilers

The [programs](../bench) are written in each language the way its programmers write it, do the same
work and print the same. [`scripts/rivals.py`](../scripts/rivals.py) builds, runs and measures them;
a compiler that isn't installed is left out. The best number of each row is in bold, whoever's it is.

<!-- rivals:start -->
Flags: Surf `-O2`, gcc `-O2`, MSVC `/O2`, Rust `2`, FTLC `-O3`, Zig `ReleaseFast`, Blood `--opt=2`, for the same kind of CPU (SSE2). Each number is the median of 5 runs on one core of the same machine (64-bit Windows); build times are the quickest of three clean builds (Zig and Blood: one). Rust+ is Rust with what a Rust programmer would change for speed.

### Speed: milliseconds a run takes

| Program | Surf | gcc | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [bytes](../bench/bytes) | **49** | 173 | 511 | 567 | 57 | 600 | 510 | 567 |
| [bytes](../bench/bytes) (variation) | **51** | 187 | 347 | 682 | 70 | 523 | 344 | 683 |
| [fib](../bench/fib) | **274** | 355 | 1,011 | 563 | 563 | 297 | 659 | 574 |
| [fib](../bench/fib) (variation) | **75** | 100 | 154 | 140 | 140 | 82 | 164 | 156 |
| [intmap](../bench/intmap) | **128** | 165 | 170 | 298 | 173 | 164 | 203 | 158 |
| [intmap](../bench/intmap) (variation) | **124** | 152 | 152 | 292 | 168 | 163 | 187 | 147 |
| [sort](../bench/sort) | **108** | 1,394 | 1,238 | 292 | 200 | 856 | 561 | 181 |
| [sort](../bench/sort) (variation) | **59** | 769 | 734 | 248 | 200 | 342 | 396 | 133 |
| [strings](../bench/strings) | **71** | 329 | 328 | 399 | 406 | 126 | 212 | 126 |
| [strings](../bench/strings) (variation) | **83** | 719 | 643 | 348 | 349 | 134 | 239 | 207 |
| [wordcount](../bench/wordcount) | **139** | 436 | 440 | 624 | 309 | 219 | 219 | 218 |
| [wordcount](../bench/wordcount) (variation) | **296** | 986 | 971 | 1,852 | 963 | 724 | 749 | 1,167 |
| [trees](../bench/trees) | **99** | 983 | 779 | 796 | 811 | 105 | 311 | 170 |
| [trees](../bench/trees) (variation) | **159** | 1,251 | 1,384 | 1,501 | 1,494 | 223 | 502 | 579 |
| [sieve](../bench/sieve) | **105** | 126 | 146 | 331 | 331 | 153 | 164 | 164 |
| [sieve](../bench/sieve) (variation) | **283** | 301 | 336 | 563 | 565 | 338 | 352 | 358 |
| [mandelbrot](../bench/mandelbrot) | **61** | 179 | 188 | 180 | 179 | 179 | 179 | 180 |
| [mandelbrot](../bench/mandelbrot) (variation) | **100** | 253 | 265 | 249 | 250 | 252 | 248 | 249 |
| [nbody](../bench/nbody) | **166** | 269 | 288 | 276 | 277 | 246 | 169 | 268 |
| [nbody](../bench/nbody) (variation) | **176** | 270 | 292 | 279 | 278 | 242 | 181 | 269 |
| [heapsort](../bench/heapsort) | **327** | 466 | 409 | 442 | 461 | 511 | 419 | 469 |
| [heapsort](../bench/heapsort) (variation) | **193** | 304 | 285 | 305 | 303 | 208 | 285 | 332 |
| [sum](../bench/sum) | **316** | 570 | 372 | 350 | 383 | 390 | 2,233 | 385 |
| [sum](../bench/sum) (variation) | **780** | 1,165 | 843 | 821 | 847 | 835 | 2,253 | 863 |
| [text](../bench/text) | **102** | 158 | 190 | 405 | 256 | 167 | 168 | 164 |
| [text](../bench/text) (variation) | **168** | 183 | 197 | 179 | 179 | 191 | 192 | 185 |
| [records](../bench/records) | **88** | 256 | 293 | 270 | 258 | 189 | 326 | 263 |
| [records](../bench/records) (variation) | **41** | 105 | 104 | 103 | 103 | 82 | 101 | 104 |
| [queues](../bench/queues) | **63** | 67 | 70 | 73 | 73 | 68 | 79 | 89 |
| [queues](../bench/queues) (variation) | **30** | **30** | 37 | 41 | 41 | 37 | 111 | 98 |
| [algorithms](../bench/algorithms) | **270** | 873 | 969 | 449 | 394 | 610 | 683 | 954 |
| [algorithms](../bench/algorithms) (variation) | **44** | 151 | 143 | 89 | 89 | 146 | 207 | 71 |
| [random](../bench/random) | **231** | 408 | 498 | 347 | 278 | 438 | 341 | 477 |
| [random](../bench/random) (variation) | **73** | 164 | 182 | 120 | 95 | 165 | 129 | 126 |
| [hello](../bench/hello) | **8** | 9 | 9 | 9 | 9 | **8** | **8** | 9 |
| [hello](../bench/hello) (variation) | **8** | **8** | **8** | 9 | 9 | **8** | **8** | 9 |

### Memory: the most a run holds at once, MB

| Program | Surf | gcc | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [bytes](../bench/bytes) | **4.7** | 5.7 | 5.4 | 5.5 | 5.3 | 4.8 | 5.0 | 5.5 |
| [bytes](../bench/bytes) (variation) | **4.7** | 5.7 | 5.4 | 5.5 | 5.3 | 4.8 | 5.0 | 5.5 |
| [fib](../bench/fib) | **3.7** | 4.7 | 4.4 | 4.7 | 4.7 | 3.8 | 4.1 | 4.7 |
| [fib](../bench/fib) (variation) | **3.7** | 4.7 | 4.5 | 4.9 | 4.9 | 3.8 | 4.3 | 4.9 |
| [intmap](../bench/intmap) | **32.2** | 55.6 | 55.2 | 58.9 | 58.8 | 69.7 | 57.5 | 39.2 |
| [intmap](../bench/intmap) (variation) | **32.2** | 55.6 | 55.2 | 58.9 | 58.8 | 69.7 | 57.5 | 39.1 |
| [sort](../bench/sort) | **84.0** | 139.4 | 139.2 | 139.5 | 139.5 | 165.8 | 162.5 | 165.2 |
| [sort](../bench/sort) (variation) | **84.5** | 139.5 | 139.2 | 139.5 | 139.5 | 165.8 | 162.5 | 165.2 |
| [strings](../bench/strings) | **37.6** | 124.6 | 124.3 | 169.3 | 169.2 | 78.9 | 117.1 | 106.3 |
| [strings](../bench/strings) (variation) | **102.8** | 173.2 | 173.0 | 269.4 | 269.4 | 127.0 | 155.3 | 275.0 |
| [wordcount](../bench/wordcount) | **50.5** | 72.4 | 72.1 | 72.6 | 72.4 | 81.4 | 71.9 | 72.4 |
| [wordcount](../bench/wordcount) (variation) | **95.5** | 144.2 | 144.2 | 186.3 | 147.5 | 159.6 | 133.4 | 158.5 |
| [trees](../bench/trees) | **5.8** | 8.6 | 8.3 | 8.6 | 8.6 | 6.9 | 6.1 | 6.5 |
| [trees](../bench/trees) (variation) | **39.4** | 76.7 | 76.4 | 76.6 | 76.6 | 40.4 | 39.7 | 52.2 |
| [sieve](../bench/sieve) | **8.7** | 9.2 | 8.9 | 9.2 | 9.2 | 9.8 | 9.0 | 9.2 |
| [sieve](../bench/sieve) (variation) | **53.7** | 54.2 | 53.9 | 54.2 | 54.2 | 54.6 | 54.0 | 54.2 |
| [mandelbrot](../bench/mandelbrot) | **3.7** | 4.7 | 4.3 | 4.7 | 4.7 | 3.8 | 4.1 | 4.7 |
| [mandelbrot](../bench/mandelbrot) (variation) | **3.7** | 4.7 | 4.3 | 4.7 | 4.7 | 3.8 | 4.1 | 4.7 |
| [nbody](../bench/nbody) | **3.7** | 4.7 | 4.4 | 4.8 | 4.8 | 4.7 | 4.1 | 4.7 |
| [nbody](../bench/nbody) (variation) | **3.7** | 4.7 | 4.4 | 4.8 | 4.8 | 4.7 | 4.1 | 4.7 |
| [heapsort](../bench/heapsort) | **35.7** | 36.2 | 35.9 | 38.9 | 38.9 | 36.7 | 51.1 | 38.9 |
| [heapsort](../bench/heapsort) (variation) | **5.3** | 5.8 | 5.5 | 7.4 | 7.4 | 6.3 | 7.7 | 7.4 |
| [sum](../bench/sum) | **4.1** | 4.9 | 4.6 | 5.2 | 5.2 | 5.2 | 4.8 | 5.4 |
| [sum](../bench/sum) (variation) | **4.5** | 5.3 | 5.0 | 6.2 | 6.1 | 5.6 | 5.3 | 6.0 |
| [text](../bench/text) | **87.0** | 139.4 | 139.2 | 139.5 | 139.5 | 156.5 | 114.4 | 139.5 |
| [text](../bench/text) (variation) | **64.5** | 72.4 | 72.1 | 72.4 | 72.4 | 81.3 | 103.2 | 72.4 |
| [records](../bench/records) | **147.7** | 156.4 | 156.2 | 156.4 | 156.4 | 175.3 | 266.7 | 156.3 |
| [records](../bench/records) (variation) | **10.9** | 14.8 | 14.6 | 14.9 | 14.9 | 16.1 | 14.3 | 14.8 |
| [queues](../bench/queues) | **27.6** | 28.2 | 27.9 | 28.2 | 28.2 | 28.7 | 28.0 | 38.7 |
| [queues](../bench/queues) (variation) | **3.7** | 4.7 | 4.4 | 4.7 | 4.7 | 4.8 | 4.1 | 4.7 |
| [algorithms](../bench/algorithms) | **79.9** | 113.6 | 111.9 | 112.3 | 112.3 | 124.9 | 112.0 | 80.3 |
| [algorithms](../bench/algorithms) (variation) | **36.0** | 53.6 | 51.9 | 52.3 | 52.3 | 68.7 | **36.0** | 84.2 |
| [random](../bench/random) | **7.7** | 9.6 | 7.9 | 8.3 | 8.3 | 8.8 | 8.0 | 8.2 |
| [random](../bench/random) (variation) | **19.8** | 21.6 | 20.0 | 20.3 | 20.3 | 20.7 | 20.1 | 20.3 |
| [hello](../bench/hello) | **3.7** | 4.6 | 4.3 | 4.7 | 4.7 | 3.8 | 4.0 | 4.6 |
| [hello](../bench/hello) (variation) | **3.7** | 4.6 | 4.3 | 4.7 | 4.7 | 3.8 | 4.0 | 4.6 |

### File size: the program's file, KB

| Program | Surf | gcc | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [bytes](../bench/bytes) | **4** | 18 | 141 | 131 | 132 | 17 | 583 | 111 |
| [bytes](../bench/bytes) (variation) | **4** | 18 | 140 | 131 | 132 | 17 | 583 | 111 |
| [fib](../bench/fib) | **3** | 18 | 140 | 131 | 131 | 18 | 582 | 113 |
| [fib](../bench/fib) (variation) | **4** | 18 | 140 | 131 | 131 | 18 | 582 | 113 |
| [intmap](../bench/intmap) | **7** | 18 | 141 | 134 | 133 | 34 | 585 | 122 |
| [intmap](../bench/intmap) (variation) | **7** | 18 | 141 | 134 | 133 | 34 | 585 | 122 |
| [sort](../bench/sort) | **10** | 18 | 141 | 138 | 135 | 38 | 592 | 150 |
| [sort](../bench/sort) (variation) | **10** | 18 | 141 | 138 | 136 | 38 | 592 | 150 |
| [strings](../bench/strings) | **7** | 18 | 144 | 132 | 132 | 63 | 587 | 112 |
| [strings](../bench/strings) (variation) | **7** | 18 | 144 | 132 | 132 | 63 | 587 | 112 |
| [wordcount](../bench/wordcount) | **15** | 19 | 145 | 138 | 136 | 40 | 593 | 131 |
| [wordcount](../bench/wordcount) (variation) | **15** | 19 | 145 | 138 | 136 | 40 | 593 | 131 |
| [trees](../bench/trees) | **6** | 23 | 141 | 132 | 132 | 34 | 583 | 113 |
| [trees](../bench/trees) (variation) | **6** | 20 | 141 | 132 | 132 | 35 | 584 | 113 |
| [sieve](../bench/sieve) | **6** | 18 | 141 | 131 | 131 | 33 | 583 | 112 |
| [sieve](../bench/sieve) (variation) | **6** | 18 | 141 | 132 | 132 | 33 | 583 | 113 |
| [mandelbrot](../bench/mandelbrot) | **3** | 18 | 141 | 131 | 131 | 17 | 583 | 111 |
| [mandelbrot](../bench/mandelbrot) (variation) | **3** | 18 | 141 | 131 | 131 | 17 | 583 | 111 |
| [nbody](../bench/nbody) | **11** | 19 | 144 | 156 | 156 | 43 | 603 | 129 |
| [nbody](../bench/nbody) (variation) | **11** | 19 | 144 | 156 | 156 | 44 | 603 | 130 |
| [heapsort](../bench/heapsort) | **8** | 18 | 141 | 132 | 132 | 33 | 583 | 111 |
| [heapsort](../bench/heapsort) (variation) | **8** | 18 | 141 | 132 | 132 | 33 | 583 | 111 |
| [sum](../bench/sum) | **7** | 17 | 141 | 131 | 131 | 33 | 583 | 110 |
| [sum](../bench/sum) (variation) | **6** | 17 | 141 | 131 | 131 | 33 | 583 | 110 |
| [text](../bench/text) | **9** | 19 | 142 | 133 | 132 | 41 | 588 | 121 |
| [text](../bench/text) (variation) | **7** | 18 | 141 | 132 | 132 | 36 | 584 | 114 |
| [records](../bench/records) | **8** | 18 | 141 | 132 | 132 | 36 | 584 | 114 |
| [records](../bench/records) (variation) | **8** | 18 | 141 | 132 | 132 | 36 | 584 | 114 |
| [queues](../bench/queues) | **10** | 19 | 143 | 134 | 134 | 35 | 584 | 116 |
| [queues](../bench/queues) (variation) | **6** | 18 | 141 | 131 | 131 | 33 | 583 | 114 |
| [algorithms](../bench/algorithms) | **29** | 53 | 172 | 155 | 148 | 49 | 604 | 160 |
| [algorithms](../bench/algorithms) (variation) | **11** | 51 | 167 | 138 | 138 | 36 | 603 | 143 |
| [random](../bench/random) | **10** | 46 | 149 | 137 | 137 | 38 | 591 | 117 |
| [random](../bench/random) (variation) | **11** | 46 | 160 | 135 | 135 | 37 | 586 | 115 |
| [hello](../bench/hello) | **2** | 17 | 111 | 130 | 130 | 16 | 582 | 101 |
| [hello](../bench/hello) (variation) | **2** | 17 | 111 | 130 | 130 | 16 | 582 | 101 |

### Build time: milliseconds to compile it

| Program | Surf | gcc | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [bytes](../bench/bytes) | **19** | 171 | 206 | 1,754 | 1,478 | 24 | 3,525 | 1,347 |
| [bytes](../bench/bytes) (variation) | **21** | 169 | 132 | 1,725 | 1,567 | 23 | 3,066 | 836 |
| [fib](../bench/fib) | **17** | 184 | 125 | 997 | 996 | 24 | 3,037 | 845 |
| [fib](../bench/fib) (variation) | **19** | 174 | 133 | 869 | 863 | 26 | 3,006 | 836 |
| [intmap](../bench/intmap) | 36 | 184 | 130 | 1,334 | 1,233 | **21** | 3,228 | 931 |
| [intmap](../bench/intmap) (variation) | 36 | 176 | 135 | 1,358 | 1,215 | **22** | 3,174 | 865 |
| [sort](../bench/sort) | 51 | 162 | 125 | 614 | 640 | **21** | 3,437 | 985 |
| [sort](../bench/sort) (variation) | 55 | 172 | 141 | 792 | 776 | **22** | 3,444 | 946 |
| [strings](../bench/strings) | 32 | 176 | 131 | 309 | 293 | **27** | 3,133 | 919 |
| [strings](../bench/strings) (variation) | 35 | 175 | 139 | 359 | 340 | **28** | 3,140 | 871 |
| [wordcount](../bench/wordcount) | 68 | 201 | 143 | 537 | 508 | **22** | 3,340 | 927 |
| [wordcount](../bench/wordcount) (variation) | 65 | 205 | 146 | 558 | 516 | **23** | 3,303 | 874 |
| [trees](../bench/trees) | **21** | 229 | 127 | 211 | 220 | 22 | 3,025 | 826 |
| [trees](../bench/trees) (variation) | **21** | 203 | 128 | 209 | 206 | **21** | 3,062 | 832 |
| [sieve](../bench/sieve) | 29 | 169 | 131 | 1,107 | 1,127 | **20** | 3,042 | 854 |
| [sieve](../bench/sieve) (variation) | 29 | 178 | 131 | 1,119 | 1,098 | **21** | 3,045 | 876 |
| [mandelbrot](../bench/mandelbrot) | **22** | 162 | 123 | 3,981 | 3,860 | 23 | 3,092 | 892 |
| [mandelbrot](../bench/mandelbrot) (variation) | **23** | 152 | 126 | 4,081 | 4,089 | 24 | 3,029 | 863 |
| [nbody](../bench/nbody) | 36 | 185 | 166 | 226 | 223 | **23** | 3,290 | 887 |
| [nbody](../bench/nbody) (variation) | 35 | 201 | 156 | 221 | 223 | **23** | 3,273 | 913 |
| [heapsort](../bench/heapsort) | 32 | 164 | 122 | 559 | 552 | **21** | 3,075 | 840 |
| [heapsort](../bench/heapsort) (variation) | 32 | 167 | 130 | 1,255 | 1,261 | **21** | 3,074 | 829 |
| [sum](../bench/sum) | 27 | 166 | 130 | 1,522 | 1,527 | **21** | 3,061 | 824 |
| [sum](../bench/sum) (variation) | 28 | 162 | 135 | 1,518 | 1,506 | **22** | 3,028 | 803 |
| [text](../bench/text) | 31 | 191 | 152 | 264 | 362 | **23** | 3,144 | 905 |
| [text](../bench/text) (variation) | 23 | 176 | 132 | 1,113 | 1,102 | **22** | 3,099 | 879 |
| [records](../bench/records) | 45 | 175 | 141 | 329 | 316 | **22** | 3,121 | 915 |
| [records](../bench/records) (variation) | 44 | 174 | 139 | 1,286 | 1,271 | **21** | 3,065 | 895 |
| [queues](../bench/queues) | 44 | 197 | 146 | 1,281 | 1,258 | **22** | 3,120 | 881 |
| [queues](../bench/queues) (variation) | 38 | 167 | 134 | 1,286 | 1,232 | **21** | 3,074 | 878 |
| [algorithms](../bench/algorithms) | 130 | 695 | 754 | 1,440 | 1,493 | **30** | 3,657 | 1,044 |
| [algorithms](../bench/algorithms) (variation) | 118 | 577 | 565 | 959 | 976 | **29** | 3,562 | 988 |
| [random](../bench/random) | 86 | 606 | 812 | 1,756 | 1,751 | **25** | 3,238 | 892 |
| [random](../bench/random) (variation) | 82 | 592 | 750 | 1,386 | 1,365 | **26** | 3,101 | 871 |
| [hello](../bench/hello) | **16** | 145 | 116 | 171 | 165 | 23 | 3,020 | 882 |
| [hello](../bench/hello) (variation) | **16** | 143 | 118 | 162 | 164 | 23 | 3,014 | 880 |
<!-- rivals:end -->

## Programs written twice: Surf and gcc compared
Seven more programs are written in C and then in Surf the way the C is written (the same text but
for what Surf spells differently: `u8` for `char`, `div` for an int's `/`, no headers), so what gcc
and Surf make of one program can be compared: its size, its speed, and what it prints.

| Program | What it is | |
|---|---|---|
| [Blocks](../examples/blocks) | a falling-blocks game; its demo plays 500 pieces by itself, rating every place a piece can land | `surf examples/blocks/blocks.sf -r` |
| [Mines](../examples/mines) | find the 40 mines in a 16 x 16 field (type `4 7` to show a square, `f 4 7` to flag it); its demo plays 40 games by rules and guesses | `surf examples/mines/mines.sf -r` |
| [Words](../examples/words) | text tools on its input: counts as `wc` does, the words used most (a hash table), the lines sorted (quicksort), the lines with a word (as `grep` does), each line's words turned around | `surf examples/words/words.sf` then `words < file.txt` |
| [Crunch](../examples/crunch) | number work: a Mandelbrot set drawn in text with whole numbers, the primes below two million, ten queens, Collatz chains, a product of matrices | `surf examples/crunch/crunch.sf -r` |
| [Threads](../examples/threads) | the primes below two million counted by four threads at once: each takes the next block of numbers from a counter under a lock, and adds what it finds to atomic counts | `surf examples/threads/threads.sf -r` |
| [Bignum](../examples/bignum) | whole numbers too big for any machine word: 3000!, the 30000th Fibonacci number, 7 to the 20000th and pi to 3000 digits; C's written by hand (digits in base 10^9), Surf's its own big integers | `surf examples/bignum/bignum.sf -r` |
| [Decimals](../examples/decimals) | money and numbers kept in tens: the monthly payments of 1,500 loans and the interest each pays month by month to the cent, a harmonic sum of 150,000 terms, e and the square root of 2 to 28 digits; C's written by hand (32-bit digits, rounded half to even as Python's), Surf's its own decimals | `surf examples/decimals/decimals.sf -r` |
| [Fractions](../examples/fractions) | exact rational numbers: the Bernoulli numbers to B(90) (Akiyama–Tanigawa), the harmonic number H(1500) and the 400th convergent of e's continued fraction, each shown by its numerator's and denominator's digits; C's written by hand (base 10^9 digits, Knuth's long division, Euclid's algorithm, kept reduced as Python's), Surf's its own fractions | `surf examples/fractions/fractions.sf -r` |
| [Maps](../examples/maps) | keys and their values: the frequencies of a generated text's 300,000 words and the ten most frequent, the Collatz chains below 100,000 remembered in a map, and a breadth-first search of a 20,000-node graph kept as a map of lists; C's written by hand (an insertion-ordered open-addressing table), Surf's its own dictionaries | `surf examples/maps/maps.sf -r` |
| [Sets](../examples/sets) | values each held once: the primes below 200,000 in a set (twin primes, Goldbach's sums), two generated texts' words (what both have, either has, only one has), a breadth-first search of a 30,000-node graph a level at a time, and the numbers below 300,000 reached from 1, taken from a set of those to do one at a time; C's written by hand (an insertion-ordered open-addressing table), Surf's its own (Python's) sets | `surf examples/sets/sets.sf -r` |
| [Queues](../examples/queues) | values taken out in the order they went in, from both ends, or the least first: the distances in a 1,200 x 800 maze (a queue), the greatest and least of each 500 of a million numbers (two queues used at both ends), 200,000 people in a circle counted out, the cheapest ways through a hilly grid (a priority queue of costs and places), and the middle one of a million numbers so far (two priority queues); C's ring and four-children heap written by hand, Surf's its own: Python's `deque`, Java's `PriorityQueue` | `surf examples/queues/queues.sf -r` |
| [Keys](../examples/keys) | maps and sets whose keys are tuples: Conway's game of life on a board without edges for 150 generations (the live cells a set of points, their neighbours counted in a map), a 320 x 320 maze searched breadth first (each open cell's distance in a map), the edit distance of two made-up sequences of 420 worked out by a function that remembers what it has worked out (in a map keyed by the two places), and every state three jugs of water can be brought to, for four sets of jugs (a set of triples); C's written by hand (each tuple packed into one 64-bit number, insertion-ordered open-addressing tables), Surf's its own (Python's) tuples, dictionaries and sets | `surf examples/keys/keys.sf -r` |
| [Arrays](../examples/arrays) | arrays' own functions, on the arrays themselves: 40 shuffling machines that cut a deck of 52 cards (`rotate_left`), swap cards a gap apart (`swap`) and turn it over (`reverse`), until it's back in order (`==`), card 0 found each round (`index`); 500 made-up numbers sorted 600 times (`sort`) and looked for (`in`, `index`, `count`); and 400 players' records sorted by score and by age (`sort_by_key`) over 120 seasons; C's written by hand (its numbers sorted by the C library's `qsort`, its records by a merge sort that keeps equal keys in order), Surf's its own arrays' functions | `surf examples/arrays/arrays.sf -r` |
| [Matrix](../examples/matrix) | linear algebra on doubles: sums, products, transposes, the determinant, LU, solving `A x = b`, the inverse, eigenvalues and eigenvectors (power iteration, Jacobi), QR, Cholesky, the rank and the singular values (SVD), each checked by putting it back together | `surf examples/matrix/matrix.sf -r` |

[Sorts](examples.md#sorts-twelve-ways-to-sort) is compared with them. Its Surf version isn't C's text (it's
twelve files in as many styles), but the sorts are the same, move for move.

`-D DEMO` builds each one's demo, which runs by itself and prints the same every time; the tests
check that the Surf version's prints exactly what the C version's does, on every target,
assembler, linker and level ([`tests/demos.rs`](../tests/demos.rs)). The tables below come from
[`scripts/compare.py`](../scripts/compare.py), which builds every program with both compilers and
measures it; run `python3 scripts/compare.py --readme` to measure on your own machine. The code's
bytes are those of the program's own instructions in its object file, on both sides: not the C
library's, nor the start-up code every executable carries, and not Surf's runtime's or its
libraries' (its lists, threads and big numbers), which Surf puts in an object of their own, as C's
library is outside a C program. The executable files are the programs as they're run, with all
the code Surf links in (each also uses the system's C library, which isn't in the file).

<!-- compare:start -->
✅ and in bold: where Surf's is smaller or faster than gcc's at every level that optimizes
(`-O2` and `-O3`; for sizes `-Os` too). The last column sets Surf's best against gcc's best:
✅ where Surf wins, ❌ where gcc does. `sse2` and `avx2`: Surf's `--cpu`, the vector
registers its `-O3` loops through arrays use (16 bytes at a time, the default, or 32).
Each gcc number is the better of two gccs': Cygwin's, which compiles the programs' POSIX
code, and MinGW-w64's, a native Windows gcc that compiles their `_WIN32` code as Surf does
(† where it's MinGW's).

Code bytes (Windows AMD64, gcc (GCC) 11.4.0 and MinGW-w64: gcc.exe (Rev5, Built by MSYS2 project) 16.1.0):

| Program | gcc `-O0` | gcc `-O2` | gcc `-O3` | gcc `-Os` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Snake | 4,160† | 2,208† | 2,400 | 1,648† | 2,996 | 2,996 | 2,996 | 2,674 | 2,674 | **1,572** ✅ | **1,418** ✅ | ✅ 14% smaller |
| Blocks | 3,984† | 1,952 | 5,264 | 1,472† | 9,768 | 9,768 | 9,768 | 8,994 | 8,994 | 1,478 | **1,395** ✅ | ✅ 5% smaller |
| Mines | 3,344 | 1,584 | 2,032 | 1,296 | 3,017 | 3,017 | 3,033 | 2,920 | 2,920 | 1,303 | **1,289** ✅ | ✅ 1% smaller |
| Words | 5,328† | 3,552 | 5,152 | 2,112† | 4,468 | 4,468 | 4,084 | 3,885 | 3,565 | 2,403 | **2,076** ✅ | ✅ 2% smaller |
| Crunch | 2,208† | 1,408 | 3,200 | 1,024 | 1,979 | 1,979 | 1,979 | 1,915 | 1,979 | 1,083 | **1,019** ✅ | ✅ 0% smaller |
| Sorts | 6,080 | 4,400 | 25,136† | 2,848 | 27,338 | 27,338 | 27,082 | 28,446 | 28,190 | **2,539** ✅ | **2,446** ✅ | ✅ 14% smaller |
| Matrix | 14,672† | 9,632 | 13,712 | 6,240† | 13,318 | 13,318 | 13,379 | 13,481 | 13,414 | 6,258 | **5,786** ✅ | ✅ 7% smaller |
| Threads | 688 | 432 | 528† | 368 | 681 | 681 | 681 | 681 | 681 | **286** ✅ | **281** ✅ | ✅ 24% smaller |
| Bignum | 3,696 | 3,072 | 4,080 | 1,936 | 30,700 | 30,700 | 30,700 | 28,307 | 28,307 | **1,604** ✅ | **1,599** ✅ | ✅ 17% smaller |
| Decimals | 13,568† | 10,800 | 19,488 | 7,936† | **4,076** ✅ | **4,076** ✅ | **4,076** ✅ | **4,076** ✅ | **4,076** ✅ | **2,481** ✅ | **2,476** ✅ | ✅ 69% smaller |
| Fractions | 10,992† | 10,016 | 11,760 | 6,176 | 22,073 | 22,073 | 22,073 | 21,343 | 21,343 | **1,952** ✅ | **1,927** ✅ | ✅ 69% smaller |
| Maps | 4,992 | 4,048 | 4,448 | 2,448† | 7,244 | 7,244 | 7,244 | 7,308 | 7,308 | **1,677** ✅ | **1,551** ✅ | ✅ 37% smaller |
| Sets | 6,352 | 5,616 | 7,200† | 3,472 | 18,961 | 18,961 | 18,961 | 18,669 | 18,669 | **2,108** ✅ | **2,051** ✅ | ✅ 41% smaller |
| Keys | 6,240 | 5,088† | 6,608 | 3,072 | 9,357 | 9,357 | 9,357 | 9,657 | 9,657 | **2,843** ✅ | **2,745** ✅ | ✅ 11% smaller |
| Queues | 6,128 | 4,160 | 4,352 | 2,736 | 8,311 | 8,311 | 8,311 | 7,479 | 7,479 | 3,359 | **2,727** ✅ | ✅ 0% smaller |
| Arrays | 3,968† | 2,592 | 7,040† | 1,680 | 1,979 | 1,979 | 2,043 | 1,915 | 2,043 | **1,038** ✅ | **1,033** ✅ | ✅ 39% smaller |
| Numpy | 6,400† | 3,328 | 5,376 | 2,592† | 3,950 | 3,950 | 3,947 | 3,884 | 3,881 | **2,072** ✅ | **2,166** ✅ | ✅ 20% smaller |
| Math | 5,344† | 4,320† | 5,680† | 2,672 | 6,213 | 6,213 | 5,987 | 6,037 | 5,774 | 2,680 | **2,615** ✅ | ✅ 2% smaller |

Bytes of each executable file (gcc's without its symbols, `-s`):

| Program | gcc `-O2` | gcc `-O3` | gcc `-Os` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Snake | 11,776 | 11,776 | 11,264 | **6,656** ✅ | **6,656** ✅ | **6,656** ✅ | **4,608** ✅ | **4,608** ✅ | **5,120** ✅ | **3,072** ✅ | ✅ 73% smaller |
| Blocks | 11,264 | 14,336 | 10,752 | 16,896 | 16,896 | 16,896 | 10,752 | 11,264 | **5,120** ✅ | **3,072** ✅ | ✅ 71% smaller |
| Mines | 10,752 | 11,264 | 10,752 | **6,144** ✅ | **6,144** ✅ | **6,656** ✅ | **4,608** ✅ | **5,120** ✅ | **4,608** ✅ | **3,072** ✅ | ✅ 71% smaller |
| Words | 12,800 | 14,336 | 11,264 | **9,216** ✅ | **9,216** ✅ | **8,704** ✅ | **5,632** ✅ | **5,632** ✅ | **6,656** ✅ | **4,096** ✅ | ✅ 64% smaller |
| Crunch | 10,752 | 12,288 | 10,240 | **6,144** ✅ | **6,144** ✅ | **7,168** ✅ | **5,120** ✅ | **5,632** ✅ | **4,096** ✅ | **2,560** ✅ | ✅ 75% smaller |
| Sorts | 13,824 | 43,520† | 12,288 | 33,792 | 33,792 | 33,792 | 33,280 | 33,280 | **7,168** ✅ | **5,632** ✅ | ✅ 54% smaller |
| Matrix | 19,456 | 24,064 | 15,872 | 21,504 | 21,504 | 21,504 | 18,432 | 18,944 | **12,800** ✅ | **10,240** ✅ | ✅ 35% smaller |
| Threads | 9,728 | 9,728 | 9,728 | **7,168** ✅ | **7,168** ✅ | **7,168** ✅ | **6,144** ✅ | **6,656** ✅ | **5,120** ✅ | **4,608** ✅ | ✅ 53% smaller |
| Bignum | 12,288 | 13,312 | 11,264 | 44,544 | 44,544 | 45,056 | 36,864 | 37,376 | 11,264 | **9,216** ✅ | ✅ 18% smaller |
| Decimals | 19,968 | 29,184 | 17,408 | 31,232 | 31,232 | 32,256 | 27,136 | 27,136 | **16,896** ✅ | **12,800** ✅ | ✅ 26% smaller |
| Fractions | 19,456 | 20,992 | 15,360 | 78,336 | 78,336 | 78,848 | 70,144 | 70,144 | 16,384 | **13,824** ✅ | ✅ 10% smaller |
| Maps | 13,312 | 13,824 | 11,776 | 21,504 | 21,504 | 21,504 | 19,968 | 20,480 | 11,776 | **10,752** ✅ | ✅ 9% smaller |
| Sets | 15,360 | 17,408 | 13,312 | 29,184 | 29,184 | 29,696 | 27,648 | 27,648 | **11,264** ✅ | **10,240** ✅ | ✅ 23% smaller |
| Keys | 15,360 | 16,384 | 12,800 | 25,088 | 25,088 | 25,088 | 22,528 | 22,528 | 14,336 | **12,288** ✅ | ✅ 4% smaller |
| Queues | 13,312 | 13,312 | 11,776 | 17,408 | 17,408 | 17,408 | 15,360 | 15,872 | **10,240** ✅ | **9,216** ✅ | ✅ 22% smaller |
| Arrays | 11,776 | 25,088† | 10,752 | 11,776 | 11,776 | 12,288 | **9,728** ✅ | **10,240** ✅ | **7,680** ✅ | **6,144** ✅ | ✅ 43% smaller |
| Numpy | 12,288 | 15,360 | 11,776 | 27,136 | 27,136 | 27,648 | 16,384 | 16,896 | 16,384 | **10,752** ✅ | ✅ 9% smaller |
| Math | 17,408 | 18,432 | 13,312 | **10,240** ✅ | **10,240** ✅ | **10,240** ✅ | **8,704** ✅ | **9,216** ✅ | **6,656** ✅ | **5,632** ✅ | ✅ 58% smaller |

Run time of each demo, many times over (millions of the processor's cycles a run takes, the least of 7, the
builds of a program run in turns):

| Program | gcc `-O0` | gcc `-O2` | gcc `-O3` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Blocks | 3,525 | 632† | 538† | 563 | 565 | 562 | **523** ✅ | **515** ✅ | 1,064 | 1,022 | ✅ 4% faster |
| Mines | 1,756† | 677 | 406† | **404** ✅ | 406 | 407 | **390** ✅ | **393** ✅ | 611 | 596 | ✅ 4% faster |
| Words | 1,552† | 536† | 522† | 569 | 569 | 554 | **504** ✅ | **506** ✅ | 828 | 602 | ✅ 3% faster |
| Crunch | 1,073† | 419† | 379† | **250** ✅ | **250** ✅ | **251** ✅ | **249** ✅ | **249** ✅ | 498 | 483 | ✅ 34% faster |
| Sorts | 1,316 | 544† | 325† | **268** ✅ | **266** ✅ | **260** ✅ | **285** ✅ | **261** ✅ | 603 | 520 | ✅ 20% faster |
| Matrix | 550† | 129† | 112† | **107** ✅ | **107** ✅ | **106** ✅ | **108** ✅ | **106** ✅ | 138 | 136 | ✅ 5% faster |
| Threads | 1,332† | 1,263† | 1,261† | **1,030** ✅ | **1,028** ✅ | **1,029** ✅ | **1,048** ✅ | **1,046** ✅ | 1,265 | 1,265 | ✅ 18% faster |
| Bignum | 3,440† | 647† | 644† | **423** ✅ | **422** ✅ | **472** ✅ | **425** ✅ | **431** ✅ | **461** ✅ | **457** ✅ | ✅ 34% faster |
| Decimals | 883† | 423† | 369† | **339** ✅ | **341** ✅ | **337** ✅ | **340** ✅ | **339** ✅ | 447 | 442 | ✅ 9% faster |
| Fractions | 311† | 220† | 204† | **66** ✅ | **66** ✅ | **65** ✅ | **66** ✅ | **66** ✅ | **77** ✅ | **76** ✅ | ✅ 68% faster |
| Maps | 360† | 192† | 190† | **141** ✅ | **144** ✅ | **141** ✅ | **140** ✅ | **141** ✅ | 203 | 196 | ✅ 26% faster |
| Sets | 684† | 362† | 360† | **247** ✅ | **250** ✅ | **245** ✅ | **247** ✅ | **245** ✅ | **340** ✅ | **336** ✅ | ✅ 32% faster |
| Keys | 770† | 344† | 352† | **262** ✅ | **264** ✅ | **262** ✅ | **260** ✅ | **259** ✅ | 402 | 405 | ✅ 25% faster |
| Queues | 1,322 | 547† | 468† | **396** ✅ | **397** ✅ | **395** ✅ | **397** ✅ | **397** ✅ | 750 | 777 | ✅ 16% faster |
| Arrays | 336† | 228† | 215† | **86** ✅ | **86** ✅ | **86** ✅ | **86** ✅ | **84** ✅ | **113** ✅ | **123** ✅ | ✅ 61% faster |
| Numpy | 85† | 28† | 28† | **27** ✅ | **27** ✅ | **26** ✅ | **26** ✅ | **26** ✅ | 39 | 38 | ✅ 7% faster |
| Math | 216† | 171† | 171† | **155** ✅ | **156** ✅ | **153** ✅ | **155** ✅ | **154** ✅ | **170** ✅ | 171 | ✅ 11% faster |

Math above is built with `--shared-runtime`: its math functions are in a library beside it,
as C's are in a DLL for gcc's (not counted for either). By default they're in the program:

|  | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` |
|---|---:|---:|---:|---:|---:|---:|---:|
| Math: bytes of the program with the functions in it | 147,456 | 147,456 | 131,584 | 145,920 | 130,048 | 40,960 | 39,424 |
| Math: bytes of the library beside it | 245,334 | 245,334 | 121,942 | 245,334 | 121,942 | 245,334 | 245,334 |
| Math: run time with the functions in it | 157 | 155 | 170 | 155 | 170 | 940 | 933 |

Each of Sorts' twelve sorts by itself: the moves it makes sorting 2,000 numbers, and the time
of sorting them that many times (millions of the processor's cycles a run takes, the least of 7, in turns; starting
the program is some of each):

| Sort | Moves | Times sorted | gcc `-O2` | gcc `-O3` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bubble | 984,437 | 40 | 156† | 178† | **152** ✅ | **153** ✅ | **97** ✅ | **153** ✅ | **96** ✅ | 348 | 318 | ✅ 38% faster |
| insertion | 986,430 | 60 | 82† | 67† | **62** ✅ | **63** ✅ | **63** ✅ | **64** ✅ | **65** ✅ | 328 | 108 | ✅ 7% faster |
| selection | 1,994 | 60 | 625† | 209† | **121** ✅ | **120** ✅ | **120** ✅ | **121** ✅ | **121** ✅ | **208** ✅ | 209 | ✅ 43% faster |
| quick | 11,559 | 1,500 | 156† | 153† | **131** ✅ | **133** ✅ | **131** ✅ | **133** ✅ | **132** ✅ | 333 | 227 | ✅ 14% faster |
| merge | 21,952 | 1,500 | 194† | 197† | **186** ✅ | **186** ✅ | **180** ✅ | **150** ✅ | **151** ✅ | 639 | 381 | ✅ 23% faster |
| heap | 20,167 | 1,500 | 384† | 324† | **285** ✅ | **286** ✅ | **287** ✅ | **285** ✅ | **286** ✅ | 363 | 369 | ✅ 12% faster |
| counting | 2,000 | 6,000 | 180† | 184† | **162** ✅ | **162** ✅ | **160** ✅ | **162** ✅ | **160** ✅ | 241 | 195 | ✅ 11% faster |
| radix | 6,000 | 4,000 | 326† | 329† | **319** ✅ | **318** ✅ | **315** ✅ | **314** ✅ | **309** ✅ | 468 | 381 | ✅ 5% faster |
| bucket | 130,077 | 400 | 124† | 123† | **96** ✅ | **88** ✅ | **93** ✅ | **94** ✅ | **98** ✅ | 352 | **118** ✅ | ✅ 28% faster |
| shell | 29,874 | 1,500 | 371† | 372† | **300** ✅ | **300** ✅ | **298** ✅ | **287** ✅ | **291** ✅ | 624 | **366** ✅ | ✅ 23% faster |
| comb | 9,363 | 2,000 | 445† | 478† | **418** ✅ | **415** ✅ | **419** ✅ | **421** ✅ | **418** ✅ | 554 | 632 | ✅ 7% faster |
| intro | 13,072 | 1,500 | 164† | 154† | **135** ✅ | **135** ✅ | **135** ✅ | **135** ✅ | **135** ✅ | 311 | 222 | ✅ 12% faster |
<!-- compare:end -->
