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
| [bytes](../bench/bytes) | **49** | 172 | 508 | 564 | 56 | 600 | 508 | 564 |
| [bytes](../bench/bytes) (variation) | **50** | 186 | 346 | 677 | 69 | 522 | 342 | 678 |
| [fib](../bench/fib) | **273** | 352 | 1,004 | 558 | 557 | 294 | 654 | 568 |
| [fib](../bench/fib) (variation) | 98 | 99 | 153 | 139 | 139 | **81** | 166 | 155 |
| [intmap](../bench/intmap) | **126** | 152 | 157 | 286 | 164 | 157 | 190 | 146 |
| [intmap](../bench/intmap) (variation) | **122** | 145 | 150 | 289 | 160 | 151 | 184 | 141 |
| [sort](../bench/sort) | **107** | 1,382 | 1,224 | 289 | 199 | 841 | 553 | 178 |
| [sort](../bench/sort) (variation) | **59** | 760 | 726 | 246 | 198 | 335 | 391 | 131 |
| [strings](../bench/strings) | **85** | 329 | 331 | 408 | 401 | 126 | 213 | 126 |
| [strings](../bench/strings) (variation) | **96** | 711 | 636 | 346 | 345 | 132 | 236 | 203 |
| [wordcount](../bench/wordcount) | **134** | 432 | 433 | 615 | 307 | 216 | 218 | 215 |
| [wordcount](../bench/wordcount) (variation) | **285** | 951 | 946 | 1,729 | 942 | 717 | 722 | 1,136 |
| [trees](../bench/trees) | 122 | 722 | 775 | 783 | 782 | **103** | 306 | 167 |
| [trees](../bench/trees) (variation) | **182** | 1,225 | 1,351 | 1,458 | 1,449 | 196 | 442 | 568 |
| [sieve](../bench/sieve) | **103** | 124 | 144 | 325 | 325 | 150 | 158 | 161 |
| [sieve](../bench/sieve) (variation) | **279** | 300 | 314 | 550 | 557 | 332 | 348 | 342 |
| [mandelbrot](../bench/mandelbrot) | **59** | 176 | 183 | 176 | 176 | 176 | 176 | 177 |
| [mandelbrot](../bench/mandelbrot) (variation) | **98** | 249 | 259 | 245 | 246 | 249 | 245 | 246 |
| [nbody](../bench/nbody) | **162** | 263 | 282 | 270 | 270 | 240 | 165 | 262 |
| [nbody](../bench/nbody) (variation) | **173** | 264 | 285 | 272 | 272 | 236 | 178 | 263 |
| [heapsort](../bench/heapsort) | **312** | 429 | 396 | 430 | 434 | 485 | 396 | 453 |
| [heapsort](../bench/heapsort) (variation) | **188** | 297 | 279 | 300 | 296 | 215 | 279 | 324 |
| [sum](../bench/sum) | **318** | 561 | 365 | 352 | 367 | 358 | 2,180 | 383 |
| [sum](../bench/sum) (variation) | **768** | 1,147 | 816 | 813 | 820 | 787 | 2,206 | 855 |
| [text](../bench/text) | **99** | 155 | 187 | 399 | 253 | 166 | 168 | 161 |
| [text](../bench/text) (variation) | **164** | 181 | 192 | 177 | 178 | 189 | 192 | 181 |
| [records](../bench/records) | **82** | 249 | 245 | 253 | 255 | 186 | 295 | 250 |
| [records](../bench/records) (variation) | **40** | 102 | 102 | 101 | 101 | 80 | 98 | 101 |
| [queues](../bench/queues) | **62** | 66 | 69 | 72 | 72 | 67 | 79 | 88 |
| [queues](../bench/queues) (variation) | **29** | **29** | 35 | 40 | 40 | 36 | 108 | 96 |
| [algorithms](../bench/algorithms) | **276** | 854 | 948 | 441 | 388 | 596 | 668 | 944 |
| [algorithms](../bench/algorithms) (variation) | **53** | 145 | 138 | 86 | 86 | 140 | 197 | 66 |
| [random](../bench/random) | **226** | 401 | 491 | 340 | 272 | 430 | 333 | 469 |
| [random](../bench/random) (variation) | **72** | 160 | 178 | 116 | 93 | 161 | 125 | 122 |
| [hello](../bench/hello) | **8** | 9 | 9 | 9 | 9 | **8** | **8** | 9 |
| [hello](../bench/hello) (variation) | **8** | **8** | **8** | 9 | 9 | **8** | **8** | 9 |

### Memory: the most a run holds at once, MB

| Program | Surf | gcc | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [bytes](../bench/bytes) | **4.7** | 5.7 | 5.4 | 5.5 | 5.3 | 4.8 | 5.0 | 5.5 |
| [bytes](../bench/bytes) (variation) | **4.7** | 5.7 | 5.4 | 5.5 | 5.3 | 4.8 | 5.0 | 5.5 |
| [fib](../bench/fib) | **3.7** | 4.7 | 4.3 | 4.7 | 4.7 | 3.8 | 4.1 | 4.7 |
| [fib](../bench/fib) (variation) | **3.7** | 4.7 | 4.5 | 4.9 | 4.9 | 3.8 | 4.3 | 4.9 |
| [intmap](../bench/intmap) | **32.3** | 55.6 | 55.2 | 58.9 | 58.8 | 69.7 | 57.5 | 39.1 |
| [intmap](../bench/intmap) (variation) | **32.2** | 55.6 | 55.2 | 58.9 | 58.8 | 69.7 | 57.5 | 39.1 |
| [sort](../bench/sort) | **84.0** | 139.5 | 139.2 | 139.5 | 139.5 | 165.8 | 162.5 | 165.2 |
| [sort](../bench/sort) (variation) | **84.5** | 139.5 | 139.2 | 139.5 | 139.5 | 165.8 | 162.5 | 165.2 |
| [strings](../bench/strings) | 99.0 | 124.6 | 124.3 | 169.3 | 169.2 | **78.9** | 117.1 | 106.3 |
| [strings](../bench/strings) (variation) | 171.7 | 173.2 | 173.0 | 269.4 | 269.4 | **127.0** | 155.3 | 275.1 |
| [wordcount](../bench/wordcount) | **50.5** | 72.4 | 72.1 | 72.6 | 72.5 | 81.4 | 71.9 | 72.4 |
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
| [sum](../bench/sum) (variation) | **4.5** | 5.3 | 5.0 | 6.1 | 6.1 | 5.6 | 5.3 | 6.0 |
| [text](../bench/text) | **87.0** | 139.4 | 139.2 | 139.6 | 139.5 | 156.9 | 114.8 | 139.5 |
| [text](../bench/text) (variation) | **64.5** | 72.3 | 72.1 | 72.4 | 72.4 | 81.3 | 103.2 | 72.4 |
| [records](../bench/records) | **147.7** | 156.4 | 156.1 | 156.4 | 156.4 | 175.3 | 266.7 | 156.3 |
| [records](../bench/records) (variation) | **10.9** | 14.8 | 14.6 | 14.9 | 14.8 | 16.1 | 14.3 | 14.7 |
| [queues](../bench/queues) | **27.6** | 28.2 | 27.9 | 28.2 | 28.2 | 28.7 | 28.0 | 38.8 |
| [queues](../bench/queues) (variation) | **3.7** | 4.7 | 4.4 | 4.7 | 4.7 | 4.8 | 4.1 | 4.7 |
| [algorithms](../bench/algorithms) | **79.8** | 113.6 | 111.9 | 112.3 | 112.3 | 124.9 | 112.0 | 80.3 |
| [algorithms](../bench/algorithms) (variation) | 51.7 | 53.6 | 51.9 | 52.3 | 52.3 | 68.7 | **36.0** | 84.2 |
| [random](../bench/random) | 8.1 | 9.6 | **7.9** | 8.3 | 8.3 | 8.8 | 8.0 | 8.2 |
| [random](../bench/random) (variation) | 20.2 | 21.6 | **20.0** | 20.3 | 20.3 | 20.7 | 20.1 | 20.3 |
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
| [wordcount](../bench/wordcount) | **16** | 19 | 145 | 138 | 136 | 40 | 593 | 131 |
| [wordcount](../bench/wordcount) (variation) | **16** | 19 | 145 | 138 | 136 | 40 | 593 | 131 |
| [trees](../bench/trees) | **5** | 23 | 141 | 132 | 132 | 34 | 583 | 113 |
| [trees](../bench/trees) (variation) | **5** | 20 | 141 | 132 | 132 | 35 | 584 | 113 |
| [sieve](../bench/sieve) | **6** | 18 | 141 | 131 | 131 | 33 | 583 | 112 |
| [sieve](../bench/sieve) (variation) | **6** | 18 | 141 | 132 | 132 | 33 | 583 | 113 |
| [mandelbrot](../bench/mandelbrot) | **4** | 18 | 141 | 131 | 131 | 17 | 583 | 111 |
| [mandelbrot](../bench/mandelbrot) (variation) | **4** | 18 | 141 | 131 | 131 | 17 | 583 | 111 |
| [nbody](../bench/nbody) | **10** | 19 | 144 | 156 | 156 | 43 | 603 | 129 |
| [nbody](../bench/nbody) (variation) | **10** | 19 | 144 | 156 | 156 | 44 | 603 | 130 |
| [heapsort](../bench/heapsort) | **8** | 18 | 141 | 132 | 132 | 33 | 583 | 111 |
| [heapsort](../bench/heapsort) (variation) | **8** | 18 | 141 | 132 | 132 | 33 | 583 | 111 |
| [sum](../bench/sum) | **7** | 17 | 141 | 131 | 131 | 33 | 583 | 110 |
| [sum](../bench/sum) (variation) | **6** | 17 | 141 | 131 | 131 | 33 | 583 | 110 |
| [text](../bench/text) | **10** | 19 | 142 | 133 | 132 | 41 | 588 | 121 |
| [text](../bench/text) (variation) | **8** | 18 | 141 | 132 | 132 | 36 | 584 | 114 |
| [records](../bench/records) | **8** | 18 | 141 | 132 | 132 | 36 | 584 | 114 |
| [records](../bench/records) (variation) | **8** | 18 | 141 | 132 | 132 | 36 | 584 | 114 |
| [queues](../bench/queues) | **10** | 19 | 143 | 134 | 134 | 35 | 584 | 116 |
| [queues](../bench/queues) (variation) | **6** | 18 | 141 | 131 | 131 | 33 | 583 | 114 |
| [algorithms](../bench/algorithms) | **26** | 53 | 172 | 155 | 148 | 49 | 604 | 160 |
| [algorithms](../bench/algorithms) (variation) | **11** | 51 | 167 | 138 | 138 | 36 | 603 | 143 |
| [random](../bench/random) | **9** | 46 | 149 | 137 | 137 | 38 | 591 | 117 |
| [random](../bench/random) (variation) | **10** | 46 | 160 | 135 | 135 | 37 | 586 | 115 |
| [hello](../bench/hello) | **2** | 17 | 111 | 130 | 130 | 16 | 582 | 101 |
| [hello](../bench/hello) (variation) | **2** | 17 | 111 | 130 | 130 | 16 | 582 | 101 |

### Build time: milliseconds to compile it

| Program | Surf | gcc | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [bytes](../bench/bytes) | 34 | 170 | 273 | 1,664 | 1,454 | **24** | 3,497 | 1,305 |
| [bytes](../bench/bytes) (variation) | 35 | 170 | 130 | 1,675 | 1,568 | **24** | 3,032 | 827 |
| [fib](../bench/fib) | 34 | 190 | 126 | 1,001 | 984 | **24** | 3,008 | 804 |
| [fib](../bench/fib) (variation) | 34 | 170 | 135 | 844 | 862 | **24** | 3,014 | 826 |
| [intmap](../bench/intmap) | 71 | 178 | 133 | 1,323 | 1,165 | **22** | 3,115 | 858 |
| [intmap](../bench/intmap) (variation) | 71 | 183 | 134 | 1,273 | 1,169 | **21** | 3,133 | 814 |
| [sort](../bench/sort) | 74 | 159 | 119 | 595 | 630 | **21** | 3,382 | 970 |
| [sort](../bench/sort) (variation) | 73 | 171 | 138 | 759 | 768 | **21** | 3,392 | 927 |
| [strings](../bench/strings) | 49 | 177 | 132 | 288 | 290 | **27** | 3,090 | 812 |
| [strings](../bench/strings) (variation) | 49 | 168 | 129 | 332 | 334 | **27** | 3,055 | 791 |
| [wordcount](../bench/wordcount) | 106 | 205 | 148 | 529 | 510 | **22** | 3,242 | 944 |
| [wordcount](../bench/wordcount) (variation) | 107 | 193 | 139 | 542 | 518 | **23** | 3,297 | 890 |
| [trees](../bench/trees) | 34 | 222 | 122 | 201 | 202 | **22** | 2,967 | 880 |
| [trees](../bench/trees) (variation) | 34 | 198 | 121 | 203 | 201 | **21** | 2,959 | 876 |
| [sieve](../bench/sieve) | 53 | 166 | 126 | 1,117 | 1,100 | **21** | 2,956 | 883 |
| [sieve](../bench/sieve) (variation) | 52 | 173 | 130 | 1,061 | 1,065 | **20** | 2,988 | 857 |
| [mandelbrot](../bench/mandelbrot) | 34 | 159 | 124 | 3,882 | 3,810 | **23** | 2,956 | 875 |
| [mandelbrot](../bench/mandelbrot) (variation) | 35 | 149 | 116 | 3,994 | 3,997 | **23** | 2,950 | 884 |
| [nbody](../bench/nbody) | 47 | 178 | 150 | 217 | 216 | **22** | 3,206 | 831 |
| [nbody](../bench/nbody) (variation) | 46 | 184 | 150 | 217 | 217 | **23** | 3,162 | 870 |
| [heapsort](../bench/heapsort) | 54 | 165 | 131 | 537 | 539 | **21** | 3,020 | 801 |
| [heapsort](../bench/heapsort) (variation) | 53 | 162 | 123 | 1,171 | 1,180 | **20** | 2,992 | 839 |
| [sum](../bench/sum) | 48 | 154 | 123 | 1,434 | 1,452 | **21** | 3,008 | 802 |
| [sum](../bench/sum) (variation) | 48 | 155 | 124 | 1,452 | 1,417 | **20** | 2,987 | 797 |
| [text](../bench/text) | 47 | 191 | 140 | 271 | 362 | **22** | 3,058 | 825 |
| [text](../bench/text) (variation) | 40 | 163 | 131 | 1,070 | 1,064 | **23** | 3,023 | 800 |
| [records](../bench/records) | 66 | 169 | 138 | 311 | 312 | **22** | 3,003 | 1,176 |
| [records](../bench/records) (variation) | 66 | 171 | 137 | 1,281 | 1,247 | **21** | 3,008 | 861 |
| [queues](../bench/queues) | 69 | 186 | 135 | 1,219 | 1,208 | **22** | 3,045 | 869 |
| [queues](../bench/queues) (variation) | 62 | 161 | 129 | 1,197 | 1,176 | **21** | 3,021 | 871 |
| [algorithms](../bench/algorithms) | 160 | 671 | 703 | 1,390 | 1,463 | **30** | 3,550 | 1,054 |
| [algorithms](../bench/algorithms) (variation) | 149 | 568 | 550 | 959 | 957 | **28** | 3,446 | 1,046 |
| [random](../bench/random) | 117 | 582 | 767 | 1,697 | 1,685 | **24** | 3,116 | 872 |
| [random](../bench/random) (variation) | 117 | 584 | 729 | 1,344 | 1,332 | **24** | 3,051 | 857 |
| [hello](../bench/hello) | 34 | 152 | 112 | 170 | 159 | **22** | 2,934 | 821 |
| [hello](../bench/hello) (variation) | 35 | 138 | 112 | 160 | 159 | **22** | 3,002 | 822 |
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
| Snake | 4,160† | 2,208† | 2,400 | 1,648† | 3,092 | 3,092 | 3,156 | 2,834 | 2,834 | **1,597** ✅ | **1,420** ✅ | ✅ 14% smaller |
| Blocks | 3,984† | 1,952 | 5,264 | 1,472† | 9,898 | 9,898 | 9,898 | 9,060 | 9,060 | 1,474 | **1,384** ✅ | ✅ 6% smaller |
| Mines | 3,344 | 1,584 | 2,032 | 1,296 | 2,441 | 2,441 | 2,441 | 2,362 | 2,362 | **1,268** ✅ | **1,210** ✅ | ✅ 7% smaller |
| Words | 5,328† | 3,552 | 5,152 | 2,112† | 4,659 | 4,659 | 4,275 | 4,205 | 3,821 | 2,428 | **2,103** ✅ | ✅ 0% smaller |
| Crunch | 2,208† | 1,408 | 3,200 | 1,024 | 2,107 | 2,107 | 2,107 | 1,979 | 1,979 | 1,054 | **995** ✅ | ✅ 3% smaller |
| Sorts | 6,080 | 4,400 | 25,136† | 2,848 | 18,368 | 18,368 | 18,048 | 23,684 | 23,364 | **2,518** ✅ | **2,396** ✅ | ✅ 16% smaller |
| Matrix | 14,672† | 9,632 | 13,712 | 6,240† | 14,104 | 14,104 | 14,165 | 14,248 | 14,309 | 6,375 | **5,686** ✅ | ✅ 9% smaller |
| Threads | 688 | 432 | 528† | 368 | 930 | 930 | 930 | 930 | 930 | **300** ✅ | **295** ✅ | ✅ 20% smaller |
| Bignum | 3,696 | 3,072 | 4,080 | 1,936 | 32,247 | 32,247 | 32,247 | 30,583 | 30,583 | **1,348** ✅ | **1,336** ✅ | ✅ 31% smaller |
| Decimals | 13,568† | 10,800 | 19,488 | 7,936† | **4,642** ✅ | **4,642** ✅ | **4,642** ✅ | **4,642** ✅ | **4,642** ✅ | **2,638** ✅ | **2,623** ✅ | ✅ 67% smaller |
| Fractions | 10,992† | 10,016 | 11,760 | 6,176 | 31,730 | 31,730 | 31,730 | 30,963 | 30,963 | **1,992** ✅ | **1,958** ✅ | ✅ 68% smaller |
| Maps | 4,992 | 4,048 | 4,448 | 2,448† | 8,588 | 8,588 | 8,588 | 8,588 | 8,588 | **1,510** ✅ | **1,502** ✅ | ✅ 39% smaller |
| Sets | 6,352 | 5,616 | 7,200† | 3,472 | 21,535 | 21,535 | 21,535 | 21,568 | 21,568 | **1,795** ✅ | **1,769** ✅ | ✅ 49% smaller |
| Keys | 6,240 | 5,088† | 6,608 | 3,072 | 12,614 | 12,614 | 12,614 | 13,023 | 13,023 | **2,791** ✅ | **2,736** ✅ | ✅ 11% smaller |
| Arrays | 3,968† | 2,592 | 7,040† | 1,680 | 2,658 | 2,658 | 2,786 | 2,594 | 2,722 | **1,066** ✅ | **1,061** ✅ | ✅ 37% smaller |
| Numpy | 6,400† | 3,328 | 5,376 | 2,592† | 4,302 | 4,302 | 4,299 | 4,220 | 4,217 | **2,080** ✅ | **2,186** ✅ | ✅ 20% smaller |
| Math | 5,344† | 4,320† | 5,680† | 2,672 | 6,534 | 6,534 | 6,292 | 6,309 | 6,046 | 2,738 | **2,611** ✅ | ✅ 2% smaller |

Bytes of each executable file (gcc's without its symbols, `-s`):

| Program | gcc `-O2` | gcc `-O3` | gcc `-Os` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Snake | 11,776 | 11,776 | 11,264 | **7,168** ✅ | **7,168** ✅ | **7,680** ✅ | **4,608** ✅ | **5,120** ✅ | **5,120** ✅ | **3,072** ✅ | ✅ 73% smaller |
| Blocks | 11,264 | 14,336 | 10,752 | 16,896 | 16,896 | 17,920 | 10,752 | 11,264 | **5,120** ✅ | **3,072** ✅ | ✅ 71% smaller |
| Mines | 10,752 | 11,264 | 10,752 | **6,144** ✅ | **6,144** ✅ | **6,656** ✅ | **4,096** ✅ | **4,608** ✅ | **4,096** ✅ | **3,072** ✅ | ✅ 71% smaller |
| Words | 12,800 | 14,336 | 11,264 | **9,728** ✅ | **9,728** ✅ | **9,728** ✅ | **6,144** ✅ | **6,144** ✅ | **7,168** ✅ | **4,096** ✅ | ✅ 64% smaller |
| Crunch | 10,752 | 12,288 | 10,240 | **5,120** ✅ | **5,120** ✅ | **5,632** ✅ | **3,584** ✅ | **4,096** ✅ | **3,584** ✅ | **2,560** ✅ | ✅ 75% smaller |
| Sorts | 13,824 | 43,520† | 12,288 | 24,064 | 24,064 | 24,064 | 26,624 | 27,136 | **7,680** ✅ | **5,632** ✅ | ✅ 54% smaller |
| Matrix | 19,456 | 24,064 | 15,872 | 23,552 | 23,552 | 24,064 | 19,968 | 20,480 | **14,336** ✅ | **10,240** ✅ | ✅ 35% smaller |
| Threads | 9,728 | 9,728 | 9,728 | **6,656** ✅ | **6,656** ✅ | **7,168** ✅ | **6,144** ✅ | **6,144** ✅ | **5,120** ✅ | **4,608** ✅ | ✅ 53% smaller |
| Bignum | 12,288 | 13,312 | 11,264 | 54,784 | 54,784 | 55,296 | 47,616 | 48,128 | 11,264 | **8,704** ✅ | ✅ 23% smaller |
| Decimals | 19,968 | 29,184 | 17,408 | 34,304 | 34,304 | 34,816 | 30,208 | 30,208 | 17,408 | **13,312** ✅ | ✅ 24% smaller |
| Fractions | 19,456 | 20,992 | 15,360 | 120,832 | 120,832 | 120,832 | 112,128 | 112,640 | 16,896 | **13,824** ✅ | ✅ 10% smaller |
| Maps | 13,312 | 13,824 | 11,776 | 22,016 | 22,016 | 23,040 | 20,480 | 20,992 | 12,288 | **10,752** ✅ | ✅ 9% smaller |
| Sets | 15,360 | 17,408 | 13,312 | 30,720 | 30,720 | 31,232 | 28,672 | 29,184 | **11,264** ✅ | **10,240** ✅ | ✅ 23% smaller |
| Keys | 15,360 | 16,384 | 12,800 | 26,624 | 26,624 | 26,624 | 24,064 | 24,576 | 13,312 | **11,776** ✅ | ✅ 8% smaller |
| Arrays | 11,776 | 25,088† | 10,752 | 11,264 | 11,264 | 11,264 | **8,192** ✅ | **9,216** ✅ | **7,168** ✅ | **5,632** ✅ | ✅ 48% smaller |
| Numpy | 12,288 | 15,360 | 11,776 | 28,160 | 28,160 | 28,672 | 17,408 | 18,432 | 16,384 | **10,752** ✅ | ✅ 9% smaller |
| Math | 17,408 | 18,432 | 13,312 | **10,240** ✅ | **10,240** ✅ | **10,240** ✅ | **9,216** ✅ | **9,728** ✅ | **6,144** ✅ | **5,120** ✅ | ✅ 62% smaller |

Run time of each demo, many times over (millions of the processor's cycles a run takes, the least of 7, the
builds of a program run in turns):

| Program | gcc `-O0` | gcc `-O2` | gcc `-O3` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Blocks | 3,454† | 626† | 531† | 558 | 557 | 555 | **522** ✅ | **517** ✅ | 1,043 | 1,003 | ✅ 3% faster |
| Mines | 1,724† | 667 | 400† | **399** ✅ | **398** ✅ | **399** ✅ | **380** ✅ | **382** ✅ | 609 | 584 | ✅ 5% faster |
| Words | 1,521† | 528† | 512† | 557 | 557 | 553 | **510** ✅ | **500** ✅ | 738 | 616 | ✅ 2% faster |
| Crunch | 1,066† | 409† | 371† | **248** ✅ | **245** ✅ | **247** ✅ | **246** ✅ | **243** ✅ | 485 | 469 | ✅ 35% faster |
| Sorts | 1,311† | 532† | 323† | **270** ✅ | **268** ✅ | **247** ✅ | **265** ✅ | **250** ✅ | 627 | 452 | ✅ 24% faster |
| Matrix | 539† | 127† | 110† | **105** ✅ | **106** ✅ | **106** ✅ | **105** ✅ | **106** ✅ | 136 | 133 | ✅ 5% faster |
| Threads | 1,308† | 1,235† | 1,235† | **1,015** ✅ | **1,016** ✅ | **1,015** ✅ | **1,033** ✅ | **1,032** ✅ | 1,261 | 1,241 | ✅ 18% faster |
| Bignum | 3,352† | 638† | 635† | **418** ✅ | **419** ✅ | **419** ✅ | **467** ✅ | **419** ✅ | **448** ✅ | **487** ✅ | ✅ 34% faster |
| Decimals | 860† | 414† | 359† | **334** ✅ | **333** ✅ | **332** ✅ | **334** ✅ | **334** ✅ | 442 | 440 | ✅ 8% faster |
| Fractions | 304† | 215† | 201† | **68** ✅ | **68** ✅ | **68** ✅ | **67** ✅ | **67** ✅ | **75** ✅ | **77** ✅ | ✅ 67% faster |
| Maps | 353† | 188† | 186† | **143** ✅ | **143** ✅ | **142** ✅ | **143** ✅ | **142** ✅ | 235 | 237 | ✅ 24% faster |
| Sets | 670† | 354† | 350† | **270** ✅ | **267** ✅ | **267** ✅ | **265** ✅ | **264** ✅ | 417 | 401 | ✅ 25% faster |
| Keys | 748† | 332† | 342† | **258** ✅ | **257** ✅ | **258** ✅ | **258** ✅ | **258** ✅ | 406 | 404 | ✅ 23% faster |
| Arrays | 326† | 221† | 209† | **94** ✅ | **94** ✅ | **93** ✅ | **91** ✅ | **90** ✅ | **110** ✅ | **120** ✅ | ✅ 57% faster |
| Numpy | 82† | 26† | 26† | **25** ✅ | 26 | **25** ✅ | **25** ✅ | **24** ✅ | 38 | 37 | ✅ 8% faster |
| Math | 212† | 168† | 166† | **153** ✅ | **152** ✅ | **150** ✅ | **152** ✅ | **151** ✅ | 167 | 166 | ✅ 10% faster |

Math above is built with `--shared-runtime`: its math functions are in a library beside it,
as C's are in a DLL for gcc's (not counted for either). By default they're in the program:

|  | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` |
|---|---:|---:|---:|---:|---:|---:|---:|
| Math: bytes of the program with the functions in it | 147,968 | 147,968 | 134,656 | 146,432 | 133,632 | 40,448 | 39,424 |
| Math: bytes of the library beside it | 247,382 | 247,382 | 122,966 | 247,382 | 122,966 | 247,382 | 247,382 |
| Math: run time with the functions in it | 153 | 151 | 166 | 154 | 167 | 899 | 908 |

Each of Sorts' twelve sorts by itself: the moves it makes sorting 2,000 numbers, and the time
of sorting them that many times (millions of the processor's cycles a run takes, the least of 7, in turns; starting
the program is some of each):

| Sort | Moves | Times sorted | gcc `-O2` | gcc `-O3` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bubble | 984,437 | 40 | 153† | 174† | **152** ✅ | **152** ✅ | **134** ✅ | 153 | **134** ✅ | 378 | 376 | ✅ 12% faster |
| insertion | 986,430 | 60 | 80† | 66† | **64** ✅ | **63** ✅ | **64** ✅ | **64** ✅ | **63** ✅ | 320 | 104 | ✅ 5% faster |
| selection | 1,994 | 60 | 603† | 204† | **119** ✅ | **119** ✅ | **120** ✅ | **121** ✅ | **121** ✅ | 204 | 205 | ✅ 42% faster |
| quick | 11,559 | 1,500 | 154† | 150† | **133** ✅ | **132** ✅ | **133** ✅ | **131** ✅ | **133** ✅ | 351 | 217 | ✅ 13% faster |
| merge | 21,952 | 1,500 | 189† | 200† | **183** ✅ | **183** ✅ | **179** ✅ | 194 | **177** ✅ | 615 | 410 | ✅ 6% faster |
| heap | 20,167 | 1,500 | 375† | 318† | **278** ✅ | **278** ✅ | **279** ✅ | **278** ✅ | **278** ✅ | 505 | 492 | ✅ 13% faster |
| counting | 2,000 | 6,000 | 177† | 179† | **158** ✅ | **158** ✅ | **155** ✅ | **156** ✅ | **155** ✅ | 230 | 183 | ✅ 12% faster |
| radix | 6,000 | 4,000 | 318† | 320† | 318 | **316** ✅ | **307** ✅ | **314** ✅ | **307** ✅ | 472 | 374 | ✅ 3% faster |
| bucket | 130,077 | 400 | 122† | 121† | **95** ✅ | **97** ✅ | **95** ✅ | **91** ✅ | **98** ✅ | 308 | **115** ✅ | ✅ 25% faster |
| shell | 29,874 | 1,500 | 359† | 359† | **286** ✅ | **290** ✅ | **285** ✅ | **280** ✅ | **274** ✅ | 568 | **354** ✅ | ✅ 24% faster |
| comb | 9,363 | 2,000 | 433† | 462† | **411** ✅ | **412** ✅ | **406** ✅ | **412** ✅ | **411** ✅ | 558 | 553 | ✅ 6% faster |
| intro | 13,072 | 1,500 | 165† | 151† | **133** ✅ | **132** ✅ | **134** ✅ | **133** ✅ | **134** ✅ | 347 | 220 | ✅ 13% faster |
<!-- compare:end -->
