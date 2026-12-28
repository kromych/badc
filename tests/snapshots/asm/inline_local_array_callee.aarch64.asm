
inline_local_array_callee.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<f1>:
               	sub	x1, x0, x0, lsl #1
               	mov	x2, #0x64               // =100
               	madd	x0, x1, x2, x0
               	ret

<f2>:
               	add	x1, x0, #0x1
               	add	x0, x1, x0, lsl #1
               	mov	x2, #0x64               // =100
               	madd	x0, x0, x2, x1
               	ret

<f3>:
               	add	x0, x0, #0x1
               	lsl	x1, x0, #1
               	mov	x2, #0x64               // =100
               	madd	x0, x1, x2, x0
               	ret

<main>:
               	mov	x3, #0x0                // =0
               	mov	x0, #-0x4               // =-4
               	mov	x1, #0x7                // =7
               	mov	x2, #0x4243             // =16963
               	movk	x2, #0xf, lsl #16
               	lsl	x4, x0, #1
               	sub	x5, x0, x4
               	madd	x5, x5, x1, x0
               	madd	x6, x3, x2, x5
               	add	x3, x0, #0x1
               	sub	x5, x0, #0x1
               	sub	x7, x3, x5
               	madd	x7, x7, x1, x3
               	madd	x6, x6, x2, x7
               	sub	x7, x4, x0
               	madd	x4, x7, x1, x4
               	madd	x4, x6, x2, x4
               	sub	x6, x5, x3
               	madd	x5, x6, x1, x5
               	madd	x4, x4, x2, x5
               	add	x3, x0, x3
               	madd	x3, x3, x1, x0
               	madd	x5, x4, x2, x3
               	add	x4, x0, #0x1
               	lsl	x3, x0, #1
               	add	x6, x4, x3
               	madd	x4, x6, x1, x4
               	madd	x5, x5, x2, x4
               	sub	x4, x0, #0x1
               	add	x6, x3, x4
               	madd	x6, x6, x1, x3
               	madd	x5, x5, x2, x6
               	add	x6, x4, x0
               	madd	x4, x6, x1, x4
               	madd	x4, x5, x2, x4
               	madd	x3, x3, x1, x0
               	madd	x3, x4, x2, x3
               	add	x4, x0, #0x1
               	lsl	x5, x4, #1
               	madd	x5, x5, x1, x4
               	madd	x5, x3, x2, x5
               	lsl	x3, x0, #1
               	lsl	x6, x3, #1
               	madd	x3, x6, x1, x3
               	madd	x3, x5, x2, x3
               	sub	x0, x0, #0x1
               	lsl	x5, x0, #1
               	madd	x0, x5, x1, x0
               	madd	x3, x3, x2, x0
               	mov	x0, x4
               	cmp	w0, #0x4
               	b.le	<addr>
               	mov	x17, #0xf8d8            // =63704
               	movk	x17, #0x33f7, lsl #16
               	cmp	w3, w17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	mov	x0, #0x0                // =0
               	ret
