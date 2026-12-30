
simd_rows_fold_over_constants.aarch64:	file format elf64-littleaarch64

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

<main>:
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xc]
               	fmov	s0, w1
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x10]
               	mov	v0.s[1], w1
               	mov	x1, #0x7fff8000         // =2147450880
               	mov	v0.s[2], w1
               	mov	x1, #-0x1               // =-1
               	mov	v1.16b, v0.16b
               	mov	v1.s[3], w1
               	ldrsw	x0, [x0, #0xc]
               	mov	x17, #0x5677            // =22135
               	movk	x17, #0x1234, lsl #16
               	sub	x0, x0, x17
               	mov	v0.h[0], w0
               	mov	x0, #-0x2               // =-2
               	mov	v0.h[1], w0
               	mov	x0, #0x3                // =3
               	mov	v0.h[2], w0
               	mov	x1, #0x7fff             // =32767
               	mov	v0.h[3], w1
               	mov	x1, #-0x8000            // =-32768
               	mov	v0.h[4], w1
               	mov	x1, #0x6                // =6
               	mov	v0.h[5], w1
               	mov	x1, #-0x7               // =-7
               	mov	v0.h[6], w1
               	mov	x1, #0x8                // =8
               	mov	v2.16b, v0.16b
               	mov	v2.h[7], w1
               	sqadd	v0.8h, v1.8h, v2.8h
               	mov	x1, v0.d[0]
               	mov	x17, #0x5679            // =22137
               	movk	x17, #0x1232, lsl #16
               	movk	x17, #0xbce2, lsl #32
               	movk	x17, #0x7899, lsl #48
               	eor	x1, x1, x17
               	mov	x2, v0.d[1]
               	mov	x17, #0x8000            // =32768
               	movk	x17, #0x7fff, lsl #16
               	movk	x17, #0xfff8, lsl #32
               	movk	x17, #0x7, lsl #48
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbz	x1, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	umov	w1, v0.h[0]
               	mov	x17, #0x5679            // =22137
               	cmp	x1, x17
               	b.ne	<addr>
               	umov	w1, v0.h[3]
               	mov	x17, #0x7899            // =30873
               	cmp	x1, x17
               	b.ne	<addr>
               	umov	w1, v0.h[4]
               	cmp	x1, #0x8, lsl #12       // =0x8000
               	b.ne	<addr>
               	umov	w1, v0.h[7]
               	cmp	x1, #0x7
               	b.eq	<addr>
               	mov	x0, #0x65               // =101
               	ret
               	sqdmulh	v0.8h, v1.8h, v2.8h
               	mov	x1, v0.d[0]
               	mov	x17, #0xffff0000        // =4294901760
               	movk	x17, #0xfffe, lsl #32
               	movk	x17, #0xf89a, lsl #48
               	eor	x1, x1, x17
               	mov	x2, v0.d[1]
               	mov	x17, #0x7fff            // =32767
               	movk	x17, #0x5, lsl #16
               	movk	x17, #0xffff, lsl #48
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbz	x1, <addr>
               	mov	x0, #0x2                // =2
               	ret
               	umov	w1, v0.h[0]
               	cbnz	x1, <addr>
               	umov	w1, v0.h[3]
               	mov	x17, #0xf89a            // =63642
               	cmp	x1, x17
               	b.ne	<addr>
               	umov	w1, v0.h[4]
               	mov	x17, #0x7fff            // =32767
               	cmp	x1, x17
               	b.ne	<addr>
               	umov	w1, v0.h[7]
               	mov	x17, #0xffff            // =65535
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x66               // =102
               	ret
               	shl	v0.4s, v1.4s, #0x9
               	mov	x1, v0.d[0]
               	mov	x17, #0xf000            // =61440
               	movk	x17, #0x68ac, lsl #16
               	movk	x17, #0xbe00, lsl #32
               	movk	x17, #0x3579, lsl #48
               	eor	x1, x1, x17
               	mov	x2, v0.d[1]
               	mov	x17, #0xff000000        // =4278190080
               	movk	x17, #0xfe00, lsl #32
               	movk	x17, #0xffff, lsl #48
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbz	x1, <addr>
               	ret
               	umov	w0, v0.h[0]
               	cmp	x0, #0xf, lsl #12       // =0xf000
               	b.ne	<addr>
               	umov	w0, v0.h[3]
               	mov	x17, #0x3579            // =13689
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[4]
               	cbnz	x0, <addr>
               	umov	w0, v0.h[7]
               	mov	x17, #0xffff            // =65535
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x67               // =103
               	ret
               	abs	v0.8h, v2.8h
               	mov	x0, v0.d[0]
               	mov	x17, #0x1               // =1
               	movk	x17, #0x2, lsl #16
               	movk	x17, #0x3, lsl #32
               	movk	x17, #0x7fff, lsl #48
               	eor	x0, x0, x17
               	mov	x1, v0.d[1]
               	mov	x17, #0x8000            // =32768
               	movk	x17, #0x6, lsl #16
               	movk	x17, #0x7, lsl #32
               	movk	x17, #0x8, lsl #48
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ret
               	umov	w0, v0.h[0]
               	cmp	x0, #0x1
               	b.ne	<addr>
               	umov	w0, v0.h[3]
               	mov	x17, #0x7fff            // =32767
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[4]
               	cmp	x0, #0x8, lsl #12       // =0x8000
               	b.ne	<addr>
               	umov	w0, v0.h[7]
               	cmp	x0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x68               // =104
               	ret
               	zip1	v0.8h, v1.8h, v2.8h
               	mov	x0, v0.d[0]
               	mov	x17, #0x5678            // =22136
               	movk	x17, #0x1, lsl #16
               	movk	x17, #0x1234, lsl #32
               	movk	x17, #0xfffe, lsl #48
               	eor	x0, x0, x17
               	mov	x1, v0.d[1]
               	mov	x17, #0xbcdf            // =48351
               	movk	x17, #0x3, lsl #16
               	movk	x17, #0xf89a, lsl #32
               	movk	x17, #0x7fff, lsl #48
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	ret
               	umov	w0, v0.h[0]
               	mov	x17, #0x5678            // =22136
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[3]
               	mov	x17, #0xfffe            // =65534
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[4]
               	mov	x17, #0xbcdf            // =48351
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[7]
               	mov	x17, #0x7fff            // =32767
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x69               // =105
               	ret
               	srhadd	v0.8h, v1.8h, v2.8h
               	mov	x0, v0.d[0]
               	mov	x17, #0x2b3d            // =11069
               	movk	x17, #0x919, lsl #16
               	movk	x17, #0xde71, lsl #32
               	movk	x17, #0x3c4d, lsl #48
               	eor	x0, x0, x17
               	mov	x1, v0.d[1]
               	mov	x17, #0x8000            // =32768
               	movk	x17, #0x4003, lsl #16
               	movk	x17, #0xfffc, lsl #32
               	movk	x17, #0x4, lsl #48
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x6                // =6
               	ret
               	umov	w0, v0.h[0]
               	mov	x17, #0x2b3d            // =11069
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[3]
               	mov	x17, #0x3c4d            // =15437
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[4]
               	cmp	x0, #0x8, lsl #12       // =0x8000
               	b.ne	<addr>
               	umov	w0, v0.h[7]
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x6a               // =106
               	ret
               	cmgt	v0.8h, v1.8h, v2.8h
               	mov	x0, v0.d[0]
               	eor	x0, x0, #0xffffffff
               	mov	x1, v0.d[1]
               	eor	x1, x1, #0xffffffff0000
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	ret
               	umov	w0, v0.h[0]
               	mov	x17, #0xffff            // =65535
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[3]
               	cbnz	x0, <addr>
               	umov	w0, v0.h[4]
               	cbnz	x0, <addr>
               	umov	w0, v0.h[7]
               	cbz	x0, <addr>
               	mov	x0, #0x6b               // =107
               	ret
               	ext	v0.16b, v1.16b, v2.16b, #0x6
               	mov	x0, v0.d[0]
               	mov	x17, #-0x766            // =-1894
               	movk	x17, #0x8000, lsl #16
               	movk	x17, #0x7fff, lsl #32
               	eor	x0, x0, x17
               	mov	x1, v0.d[1]
               	mov	x17, #-0xfffe0001       // =-4294836225
               	movk	x17, #0xfffe, lsl #32
               	movk	x17, #0x3, lsl #48
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	ret
               	umov	w0, v0.h[0]
               	mov	x17, #0xf89a            // =63642
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[3]
               	mov	x17, #0xffff            // =65535
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[4]
               	mov	x17, #0xffff            // =65535
               	cmp	x0, x17
               	b.ne	<addr>
               	umov	w0, v0.h[7]
               	cmp	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x6c               // =108
               	ret
               	sqsub	v0.8h, v1.8h, v2.8h
               	smov	x0, v0.h[5]
               	mov	x17, #0x7ff9            // =32761
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ret
               	mov	x0, #0x0                // =0
               	ret
