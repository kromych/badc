
int128_fp_convert.aarch64:	file format elf64-littleaarch64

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

<chk_to_fp>:
               	stp	x20, x21, [sp, #-0x40]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	mov	x7, x0
               	mov	x0, x6
               	mov	x22, x5
               	mov	x21, x4
               	mov	x20, x3
               	adrp	x6, <page>
               	str	x7, [x6, #0x20]
               	adrp	x7, <page>
               	str	x1, [x7, #0x28]
               	ldr	x8, [x6, #0x20]
               	ldr	x10, [x7, #0x28]
               	clz	x9, x8
               	mov	x12, #0x40              // =64
               	sub	x1, x12, x9
               	and	x9, x9, #0x3f
               	mov	x13, #-0x1              // =-1
               	lsr	x9, x13, x9
               	cmp	w1, #0x0
               	cset	x11, ne
               	mul	x9, x9, x11
               	and	x9, x10, x9
               	cmp	x9, #0x0
               	cset	x15, ne
               	and	x9, x1, #0x3f
               	mov	x14, #0x3f              // =63
               	sub	x3, x14, x9
               	lsr	x11, x1, #6
               	neg	x11, x11
               	lsr	x5, x8, x9
               	lsl	x8, x8, x3
               	lsr	x9, x10, x9
               	orr	x8, x9, x8, lsl #1
               	bic	x8, x8, x11
               	and	x9, x5, x11
               	orr	x8, x8, x9
               	orr	x8, x8, x15
               	ucvtf	d0, x8
               	add	x1, x1, #0x3ff
               	lsl	x1, x1, #52
               	fmov	d1, x1
               	fmul	d0, d0, d1
               	fmov	x1, d0
               	cmp	x1, x2
               	b.eq	<addr>
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	ldr	x2, [x6, #0x20]
               	ldr	x9, [x7, #0x28]
               	clz	x8, x2
               	sub	x1, x12, x8
               	and	x3, x8, #0x3f
               	lsr	x3, x13, x3
               	cmp	w1, #0x0
               	cset	x8, ne
               	mul	x3, x3, x8
               	and	x3, x9, x3
               	cmp	x3, #0x0
               	cset	x3, ne
               	and	x8, x1, #0x3f
               	sub	x11, x14, x8
               	lsr	x10, x1, #6
               	neg	x10, x10
               	lsr	x13, x2, x8
               	lsl	x2, x2, x11
               	lsr	x8, x9, x8
               	orr	x2, x8, x2, lsl #1
               	bic	x2, x2, x10
               	and	x8, x13, x10
               	orr	x2, x2, x8
               	orr	x2, x2, x3
               	ucvtf	s0, x2
               	fcvt	d0, s0
               	add	x1, x1, #0x3ff
               	lsl	x1, x1, #52
               	fmov	d1, x1
               	fmul	d0, d0, d1
               	fcvt	s0, d0
               	str	s0, [sp, #0x28]
               	ldr	w1, [sp, #0x28]
               	cmp	w1, w20
               	b.eq	<addr>
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	ldr	x2, [x6, #0x20]
               	ldr	x3, [x7, #0x28]
               	asr	x1, x2, #63
               	eor	x3, x3, x1
               	eor	x2, x2, x1
               	cmp	x3, x1
               	cset	x4, lo
               	sub	x6, x3, x1
               	sub	x2, x2, x1
               	sub	x2, x2, x4
               	and	x4, x1, #0x8000000000000000
               	clz	x3, x2
               	mov	x8, #0x40               // =64
               	sub	x1, x8, x3
               	and	x3, x3, #0x3f
               	mov	x9, #-0x1               // =-1
               	lsr	x3, x9, x3
               	cmp	w1, #0x0
               	cset	x7, ne
               	mul	x3, x3, x7
               	and	x3, x6, x3
               	cmp	x3, #0x0
               	cset	x11, ne
               	and	x3, x1, #0x3f
               	mov	x10, #0x3f              // =63
               	sub	x12, x10, x3
               	lsr	x7, x1, #6
               	neg	x7, x7
               	lsr	x14, x2, x3
               	lsl	x2, x2, x12
               	lsr	x3, x6, x3
               	orr	x2, x3, x2, lsl #1
               	bic	x2, x2, x7
               	and	x3, x14, x7
               	orr	x2, x2, x3
               	orr	x2, x2, x11
               	ucvtf	d0, x2
               	add	x1, x1, #0x3ff
               	orr	x1, x4, x1, lsl #52
               	fmov	d1, x1
               	fmul	d0, d0, d1
               	fmov	x1, d0
               	cmp	x1, x21
               	b.eq	<addr>
               	add	x0, x0, #0x2
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	adrp	x1, <page>
               	ldr	x2, [x1, #0x20]
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x28]
               	asr	x1, x2, #63
               	eor	x3, x3, x1
               	eor	x2, x2, x1
               	cmp	x3, x1
               	cset	x5, lo
               	sub	x4, x3, x1
               	sub	x2, x2, x1
               	sub	x2, x2, x5
               	and	x5, x1, #0x8000000000000000
               	clz	x3, x2
               	sub	x1, x8, x3
               	and	x3, x3, #0x3f
               	lsr	x3, x9, x3
               	cmp	w1, #0x0
               	cset	x6, ne
               	mul	x3, x3, x6
               	and	x3, x4, x3
               	cmp	x3, #0x0
               	cset	x7, ne
               	and	x3, x1, #0x3f
               	sub	x8, x10, x3
               	lsr	x6, x1, #6
               	neg	x6, x6
               	lsr	x10, x2, x3
               	lsl	x2, x2, x8
               	lsr	x3, x4, x3
               	orr	x2, x3, x2, lsl #1
               	bic	x2, x2, x6
               	and	x3, x10, x6
               	orr	x2, x2, x3
               	orr	x2, x2, x7
               	ucvtf	s0, x2
               	fcvt	d0, s0
               	add	x1, x1, #0x3ff
               	orr	x1, x5, x1, lsl #52
               	fmov	d1, x1
               	fmul	d0, d0, d1
               	fcvt	s0, d0
               	str	s0, [sp, #0x28]
               	ldr	w1, [sp, #0x28]
               	cmp	w1, w22
               	b.eq	<addr>
               	add	x0, x0, #0x3
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret

<chk_from_fp>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x11, x0
               	mov	x20, x2
               	adrp	x7, <page>
               	str	d0, [x7, #0x30]
               	ldr	d0, [x7, #0x30]
               	fmov	x2, d0
               	asr	x13, x2, #63
               	and	x3, x2, #0x7fffffffffffffff
               	lsr	x3, x3, #52
               	sub	x8, x3, #0x3ff
               	and	x2, x2, #0xfffffffffffff
               	orr	x5, x2, #0x10000000000000
               	sub	x3, x3, #0x433
               	asr	x2, x3, #63
               	eor	x3, x3, x2
               	sub	x3, x3, x2
               	mov	x0, #0x0                // =0
               	and	x4, x3, #0x7f
               	and	x3, x3, #0x3f
               	mov	x12, #0x3f              // =63
               	sub	x9, x12, x3
               	lsr	x4, x4, #6
               	neg	x6, x4
               	mvn	x4, x6
               	lsl	x10, x5, x3
               	lsr	x14, x5, x9
               	lsl	x15, x0, x3
               	orr	x14, x15, x14, lsr #1
               	and	x15, x10, x4
               	and	x14, x14, x4
               	and	x10, x10, x6
               	orr	x14, x14, x10
               	lsr	x10, x0, x3
               	lsl	x9, x0, x9
               	lsr	x3, x5, x3
               	orr	x3, x3, x9, lsl #1
               	and	x3, x3, x4
               	and	x5, x10, x6
               	orr	x5, x3, x5
               	and	x4, x10, x4
               	mvn	x3, x2
               	and	x6, x15, x3
               	and	x5, x5, x2
               	orr	x5, x6, x5
               	and	x3, x14, x3
               	and	x2, x4, x2
               	orr	x3, x3, x2
               	asr	x2, x8, #63
               	mvn	x2, x2
               	and	x4, x5, x2
               	and	x5, x3, x2
               	cmp	w8, #0x80
               	cset	x2, ge
               	neg	x2, x2
               	mvn	x3, x2
               	and	x4, x4, x3
               	orr	x4, x4, x2
               	and	x3, x5, x3
               	orr	x3, x3, x2
               	mvn	x2, x13
               	and	x4, x4, x2
               	and	x2, x3, x2
               	cmp	x2, x11
               	b.ne	<addr>
               	cmp	x4, x1
               	b.eq	<addr>
               	mov	x0, x20
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	ldr	d0, [x7, #0x30]
               	fmov	x3, d0
               	asr	x2, x3, #63
               	and	x4, x3, #0x7fffffffffffffff
               	lsr	x4, x4, #52
               	sub	x8, x4, #0x3ff
               	and	x3, x3, #0xfffffffffffff
               	orr	x6, x3, #0x10000000000000
               	sub	x4, x4, #0x433
               	asr	x3, x4, #63
               	eor	x4, x4, x3
               	sub	x4, x4, x3
               	and	x5, x4, #0x7f
               	and	x4, x4, #0x3f
               	sub	x9, x12, x4
               	lsr	x5, x5, #6
               	neg	x7, x5
               	mvn	x5, x7
               	lsl	x10, x6, x4
               	lsr	x12, x6, x9
               	lsl	x13, x0, x4
               	orr	x12, x13, x12, lsr #1
               	and	x13, x10, x5
               	and	x12, x12, x5
               	and	x10, x10, x7
               	orr	x12, x12, x10
               	lsr	x10, x0, x4
               	lsl	x9, x0, x9
               	lsr	x4, x6, x4
               	orr	x4, x4, x9, lsl #1
               	and	x4, x4, x5
               	and	x6, x10, x7
               	orr	x6, x4, x6
               	and	x5, x10, x5
               	mvn	x4, x3
               	and	x7, x13, x4
               	and	x6, x6, x3
               	orr	x6, x7, x6
               	and	x4, x12, x4
               	and	x3, x5, x3
               	orr	x4, x4, x3
               	asr	x3, x8, #63
               	mvn	x3, x3
               	and	x5, x6, x3
               	and	x6, x4, x3
               	cmp	w8, #0x80
               	cset	x3, ge
               	neg	x3, x3
               	eor	x4, x5, x2
               	eor	x5, x6, x2
               	cmp	x4, x2
               	cset	x6, lo
               	sub	x4, x4, x2
               	sub	x5, x5, x2
               	sub	x5, x5, x6
               	mvn	x6, x2
               	eor	x7, x2, #0x7fffffffffffffff
               	mvn	x2, x3
               	and	x4, x4, x2
               	and	x6, x6, x3
               	orr	x4, x4, x6
               	and	x2, x5, x2
               	and	x3, x7, x3
               	orr	x2, x2, x3
               	cmp	x2, x11
               	b.ne	<addr>
               	cmp	x4, x1
               	b.eq	<addr>
               	add	x0, x20, #0x1
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	mov	x2, #0x0                // =0
               	mov	x3, #0x0                // =0
               	mov	x4, #0x0                // =0
               	mov	x5, #0x0                // =0
               	mov	x6, #0x1                // =1
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	mov	x2, #0x3ff0000000000000 // =4607182418800017408
               	mov	x3, #0x3f800000         // =1065353216
               	mov	x4, #0x3ff0000000000000 // =4607182418800017408
               	mov	x5, #0x3f800000         // =1065353216
               	mov	x6, #0x5                // =5
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0x5                // =5
               	mov	x2, #0x4014000000000000 // =4617315517961601024
               	mov	x3, #0x40a00000         // =1084227584
               	mov	x4, #0x4014000000000000 // =4617315517961601024
               	mov	x5, #0x40a00000         // =1084227584
               	mov	x6, #0x9                // =9
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0x20000000000000   // =9007199254740992
               	mov	x2, #0x4340000000000000 // =4845873199050653696
               	mov	x3, #0x5a000000         // =1509949440
               	mov	x4, #0x4340000000000000 // =4845873199050653696
               	mov	x5, #0x5a000000         // =1509949440
               	mov	x6, #0xd                // =13
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	movk	x1, #0x20, lsl #48
               	mov	x2, #0x4340000000000000 // =4845873199050653696
               	mov	x3, #0x5a000000         // =1509949440
               	mov	x4, #0x4340000000000000 // =4845873199050653696
               	mov	x5, #0x5a000000         // =1509949440
               	mov	x6, #0x11               // =17
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0x3                // =3
               	movk	x1, #0x20, lsl #48
               	mov	x2, #0x2                // =2
               	movk	x2, #0x4340, lsl #48
               	mov	x3, #0x5a000000         // =1509949440
               	mov	x4, #0x2                // =2
               	movk	x4, #0x4340, lsl #48
               	mov	x5, #0x5a000000         // =1509949440
               	mov	x6, #0x15               // =21
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x1               // =-1
               	mov	x2, #0x43f0000000000000 // =4895412794951729152
               	mov	x3, #0x5f800000         // =1602224128
               	mov	x4, #0x43f0000000000000 // =4895412794951729152
               	mov	x5, #0x5f800000         // =1602224128
               	mov	x6, #0x19               // =25
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #0x43e0000000000000 // =4890909195324358656
               	mov	x3, #0x5f000000         // =1593835520
               	mov	x4, #0x43e0000000000000 // =4890909195324358656
               	mov	x5, #0x5f000000         // =1593835520
               	mov	x6, #0x1d               // =29
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x2, #0x43f0000000000000 // =4895412794951729152
               	mov	x3, #0x5f800000         // =1602224128
               	mov	x4, #0x43f0000000000000 // =4895412794951729152
               	mov	x5, #0x5f800000         // =1602224128
               	mov	x6, #0x21               // =33
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	mov	x1, #0x0                // =0
               	mov	x2, #0x4414000000000000 // =4905545894113312768
               	mov	x3, #0x60a00000         // =1621098496
               	mov	x4, #0x4414000000000000 // =4905545894113312768
               	mov	x5, #0x60a00000         // =1621098496
               	mov	x6, #0x25               // =37
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1000000000000    // =281474976710656
               	mov	x1, #0x1                // =1
               	mov	x2, #0x46f0000000000000 // =5111585577065512960
               	mov	x3, #0x77800000         // =2004877312
               	mov	x4, #0x46f0000000000000 // =5111585577065512960
               	mov	x5, #0x77800000         // =2004877312
               	mov	x6, #0x29               // =41
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	movk	x0, #0x1, lsl #48
               	mov	x1, #0x1                // =1
               	mov	x2, #0x10               // =16
               	movk	x2, #0x46f0, lsl #48
               	mov	x3, #0x77800000         // =2004877312
               	mov	x4, #0x10               // =16
               	movk	x4, #0x46f0, lsl #48
               	mov	x5, #0x77800000         // =2004877312
               	mov	x6, #0x2d               // =45
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1               // =-1
               	mov	x1, #-0x1               // =-1
               	mov	x2, #0x47f0000000000000 // =5183643171103440896
               	mov	x3, #0x7f800000         // =2139095040
               	mov	x4, #-0x4010000000000000 // =-4616189618054758400
               	mov	x5, #0xbf800000         // =3212836864
               	mov	x6, #0x31               // =49
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x8000000000000000 // =-9223372036854775808
               	mov	x1, #0x0                // =0
               	mov	x2, #0x47e0000000000000 // =5179139571476070400
               	mov	x3, #0x7f000000         // =2130706432
               	mov	x4, #-0x3820000000000000 // =-4044232465378705408
               	mov	x5, #0xff000000         // =4278190080
               	mov	x6, #0x35               // =53
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7fffffffffffffff // =9223372036854775807
               	mov	x1, #-0x1               // =-1
               	mov	x2, #0x47e0000000000000 // =5179139571476070400
               	mov	x3, #0x7f000000         // =2130706432
               	mov	x4, #0x47e0000000000000 // =5179139571476070400
               	mov	x5, #0x7f000000         // =2130706432
               	mov	x6, #0x39               // =57
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6677             // =26231
               	movk	x0, #0x4455, lsl #16
               	movk	x0, #0x2233, lsl #32
               	movk	x0, #0x11, lsl #48
               	mov	x1, #0xeeff             // =61183
               	movk	x1, #0xccdd, lsl #16
               	movk	x1, #0xaabb, lsl #32
               	movk	x1, #0x8899, lsl #48
               	mov	x2, #0x6678             // =26232
               	movk	x2, #0x4455, lsl #16
               	movk	x2, #0x2233, lsl #32
               	movk	x2, #0x4731, lsl #48
               	mov	x3, #0x119a             // =4506
               	movk	x3, #0x7989, lsl #16
               	mov	x4, #0x6678             // =26232
               	movk	x4, #0x4455, lsl #16
               	movk	x4, #0x2233, lsl #32
               	movk	x4, #0x4731, lsl #48
               	mov	x5, #0x119a             // =4506
               	movk	x5, #0x7989, lsl #16
               	mov	x6, #0x3d               // =61
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	fmov	d0, x0
               	mov	x1, x0
               	mov	x2, #0x41               // =65
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	ldr	d0, [x16]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x3                // =3
               	mov	x2, #0x43               // =67
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	mov	x2, #0x45               // =69
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #-0.50000000
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	mov	x2, #0x47               // =71
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x8]
               	adrp	x0, <page>
               	str	d0, [x0, #0x30]
               	ldr	d0, [x0, #0x30]
               	fmov	x1, d0
               	asr	x0, x1, #63
               	and	x2, x1, #0x7fffffffffffffff
               	lsr	x2, x2, #52
               	sub	x7, x2, #0x3ff
               	and	x1, x1, #0xfffffffffffff
               	orr	x5, x1, #0x10000000000000
               	sub	x2, x2, #0x433
               	asr	x1, x2, #63
               	eor	x2, x2, x1
               	sub	x3, x2, x1
               	mov	x2, #0x0                // =0
               	and	x4, x3, #0x7f
               	and	x3, x3, #0x3f
               	mov	x6, #0x3f               // =63
               	sub	x8, x6, x3
               	lsr	x4, x4, #6
               	neg	x6, x4
               	mvn	x4, x6
               	lsl	x9, x5, x3
               	lsr	x10, x5, x8
               	lsl	x11, x2, x3
               	orr	x10, x11, x10, lsr #1
               	and	x11, x9, x4
               	and	x10, x10, x4
               	and	x9, x9, x6
               	orr	x10, x10, x9
               	lsr	x9, x2, x3
               	lsl	x8, x2, x8
               	lsr	x3, x5, x3
               	orr	x3, x3, x8, lsl #1
               	and	x3, x3, x4
               	and	x5, x9, x6
               	orr	x5, x3, x5
               	and	x4, x9, x4
               	mvn	x3, x1
               	and	x6, x11, x3
               	and	x5, x5, x1
               	orr	x5, x6, x5
               	and	x3, x10, x3
               	and	x1, x4, x1
               	orr	x3, x3, x1
               	asr	x1, x7, #63
               	mvn	x1, x1
               	and	x4, x5, x1
               	and	x5, x3, x1
               	cmp	w7, #0x80
               	cset	x1, ge
               	neg	x1, x1
               	eor	x3, x4, x0
               	eor	x4, x5, x0
               	cmp	x3, x0
               	cset	x5, lo
               	sub	x3, x3, x0
               	sub	x4, x4, x0
               	sub	x4, x4, x5
               	mvn	x5, x0
               	eor	x6, x0, #0x7fffffffffffffff
               	mvn	x0, x1
               	and	x3, x3, x0
               	and	x5, x5, x1
               	orr	x3, x3, x5
               	and	x0, x4, x0
               	and	x1, x6, x1
               	orr	x0, x0, x1
               	cmn	x0, #0x1
               	b.ne	<addr>
               	cmn	x3, #0x3
               	b.eq	<addr>
               	mov	x0, #0x49               // =73
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x10]
               	mov	x0, x2
               	mov	x1, #0xcedc0000         // =3470524416
               	movk	x1, #0xb486, lsl #32
               	movk	x1, #0xd02a, lsl #48
               	mov	x2, #0x4b               // =75
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x43f0000000000000 // =4895412794951729152
               	fmov	d0, x16
               	mov	x0, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x2, #0x4d               // =77
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x45c0000000000000 // =5026017184145473536
               	fmov	d0, x16
               	mov	x0, #0x20000000         // =536870912
               	mov	x1, #0x0                // =0
               	mov	x2, #0x4f               // =79
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #-0x3820000000000000 // =-4044232465378705408
               	fmov	d0, x16
               	adrp	x0, <page>
               	str	d0, [x0, #0x30]
               	ldr	d0, [x0, #0x30]
               	fmov	x0, d0
               	asr	x1, x0, #63
               	and	x2, x0, #0x7fffffffffffffff
               	lsr	x2, x2, #52
               	sub	x8, x2, #0x3ff
               	and	x0, x0, #0xfffffffffffff
               	orr	x6, x0, #0x10000000000000
               	sub	x0, x2, #0x433
               	asr	x2, x0, #63
               	eor	x0, x0, x2
               	sub	x3, x0, x2
               	mov	x0, #0x0                // =0
               	and	x5, x3, #0x7f
               	and	x3, x3, #0x3f
               	mov	x4, #0x3f               // =63
               	sub	x9, x4, x3
               	lsr	x5, x5, #6
               	neg	x7, x5
               	mvn	x5, x7
               	lsl	x10, x6, x3
               	lsr	x11, x6, x9
               	lsl	x12, x0, x3
               	orr	x11, x12, x11, lsr #1
               	and	x12, x10, x5
               	and	x11, x11, x5
               	and	x10, x10, x7
               	orr	x11, x11, x10
               	lsr	x10, x0, x3
               	lsl	x9, x0, x9
               	lsr	x3, x6, x3
               	orr	x3, x3, x9, lsl #1
               	and	x3, x3, x5
               	and	x6, x10, x7
               	orr	x6, x3, x6
               	and	x5, x10, x5
               	mvn	x3, x2
               	and	x7, x12, x3
               	and	x6, x6, x2
               	orr	x6, x7, x6
               	and	x3, x11, x3
               	and	x2, x5, x2
               	orr	x3, x3, x2
               	asr	x2, x8, #63
               	mvn	x2, x2
               	and	x5, x6, x2
               	and	x6, x3, x2
               	cmp	w8, #0x80
               	cset	x2, ge
               	neg	x2, x2
               	eor	x3, x5, x1
               	eor	x5, x6, x1
               	cmp	x3, x1
               	cset	x6, lo
               	sub	x3, x3, x1
               	sub	x5, x5, x1
               	sub	x5, x5, x6
               	mvn	x6, x1
               	eor	x7, x1, #0x7fffffffffffffff
               	mvn	x1, x2
               	and	x3, x3, x1
               	and	x6, x6, x2
               	orr	x3, x3, x6
               	and	x1, x5, x1
               	and	x2, x7, x2
               	orr	x1, x1, x2
               	mov	x17, #-0x8000000000000000 // =-9223372036854775808
               	cmp	x1, x17
               	b.ne	<addr>
               	cbz	x3, <addr>
               	mov	x1, #0x51               // =81
               	cbz	x1, <addr>
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	fmov	s0, #2.50000000
               	str	s0, [x1, #0x38]
               	ldr	s0, [x1, #0x38]
               	fcvt	d0, s0
               	fmov	x2, d0
               	asr	x9, x2, #63
               	and	x3, x2, #0x7fffffffffffffff
               	lsr	x3, x3, #52
               	sub	x5, x3, #0x3ff
               	and	x2, x2, #0xfffffffffffff
               	orr	x6, x2, #0x10000000000000
               	sub	x3, x3, #0x433
               	asr	x2, x3, #63
               	eor	x3, x3, x2
               	sub	x3, x3, x2
               	and	x7, x3, #0x7f
               	and	x3, x3, #0x3f
               	sub	x10, x4, x3
               	lsr	x7, x7, #6
               	neg	x7, x7
               	mvn	x8, x7
               	lsl	x11, x6, x3
               	and	x11, x11, x8
               	lsr	x12, x0, x3
               	lsl	x10, x0, x10
               	lsr	x3, x6, x3
               	orr	x3, x3, x10, lsl #1
               	and	x3, x3, x8
               	and	x6, x12, x7
               	orr	x3, x3, x6
               	bic	x6, x11, x2
               	and	x2, x3, x2
               	orr	x2, x6, x2
               	asr	x3, x5, #63
               	bic	x3, x2, x3
               	cmp	w5, #0x80
               	cset	x2, ge
               	neg	x2, x2
               	bic	x3, x3, x2
               	orr	x2, x3, x2
               	bic	x2, x2, x9
               	cmp	x2, #0x2
               	b.ne	<addr>
               	ldr	s0, [x1, #0x38]
               	fcvt	d0, s0
               	fmov	x2, d0
               	asr	x9, x2, #63
               	and	x3, x2, #0x7fffffffffffffff
               	lsr	x3, x3, #52
               	sub	x5, x3, #0x3ff
               	and	x2, x2, #0xfffffffffffff
               	orr	x6, x2, #0x10000000000000
               	sub	x3, x3, #0x433
               	asr	x2, x3, #63
               	eor	x3, x3, x2
               	sub	x3, x3, x2
               	and	x7, x3, #0x7f
               	and	x3, x3, #0x3f
               	sub	x10, x4, x3
               	lsr	x7, x7, #6
               	neg	x7, x7
               	mvn	x8, x7
               	lsl	x11, x6, x3
               	lsr	x6, x6, x10
               	lsl	x10, x0, x3
               	orr	x6, x10, x6, lsr #1
               	and	x6, x6, x8
               	and	x7, x11, x7
               	orr	x6, x6, x7
               	lsr	x3, x0, x3
               	and	x3, x3, x8
               	bic	x6, x6, x2
               	and	x2, x3, x2
               	orr	x2, x6, x2
               	asr	x3, x5, #63
               	bic	x3, x2, x3
               	cmp	w5, #0x80
               	cset	x2, ge
               	neg	x2, x2
               	bic	x3, x3, x2
               	orr	x2, x3, x2
               	bic	x2, x2, x9
               	cbz	x2, <addr>
               	mov	x0, #0x53               // =83
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #-3.50000000
               	str	s0, [x1, #0x38]
               	ldr	s0, [x1, #0x38]
               	fcvt	d0, s0
               	fmov	x2, d0
               	asr	x5, x2, #63
               	and	x3, x2, #0x7fffffffffffffff
               	lsr	x3, x3, #52
               	sub	x6, x3, #0x3ff
               	and	x2, x2, #0xfffffffffffff
               	orr	x7, x2, #0x10000000000000
               	sub	x3, x3, #0x433
               	asr	x2, x3, #63
               	eor	x3, x3, x2
               	sub	x3, x3, x2
               	and	x8, x3, #0x7f
               	and	x3, x3, #0x3f
               	sub	x9, x4, x3
               	lsr	x4, x8, #6
               	neg	x4, x4
               	mvn	x8, x4
               	lsl	x10, x7, x3
               	and	x10, x10, x8
               	lsr	x11, x0, x3
               	lsl	x9, x0, x9
               	lsr	x3, x7, x3
               	orr	x3, x3, x9, lsl #1
               	and	x3, x3, x8
               	and	x4, x11, x4
               	orr	x3, x3, x4
               	bic	x4, x10, x2
               	and	x2, x3, x2
               	orr	x2, x4, x2
               	asr	x3, x6, #63
               	bic	x3, x2, x3
               	cmp	w6, #0x80
               	cset	x2, ge
               	neg	x2, x2
               	eor	x3, x3, x5
               	sub	x3, x3, x5
               	bic	x3, x3, x2
               	bic	x2, x2, x5
               	orr	x2, x3, x2
               	cmn	x2, #0x3
               	b.ne	<addr>
               	ldr	s0, [x1, #0x38]
               	fcvt	d0, s0
               	fmov	x2, d0
               	asr	x1, x2, #63
               	and	x3, x2, #0x7fffffffffffffff
               	lsr	x3, x3, #52
               	sub	x8, x3, #0x3ff
               	and	x2, x2, #0xfffffffffffff
               	orr	x6, x2, #0x10000000000000
               	sub	x3, x3, #0x433
               	asr	x2, x3, #63
               	eor	x3, x3, x2
               	sub	x3, x3, x2
               	and	x5, x3, #0x7f
               	and	x3, x3, #0x3f
               	mov	x4, #0x3f               // =63
               	sub	x9, x4, x3
               	lsr	x5, x5, #6
               	neg	x7, x5
               	mvn	x5, x7
               	lsl	x10, x6, x3
               	lsr	x11, x6, x9
               	lsl	x12, x0, x3
               	orr	x11, x12, x11, lsr #1
               	and	x12, x10, x5
               	and	x11, x11, x5
               	and	x10, x10, x7
               	orr	x11, x11, x10
               	lsr	x10, x0, x3
               	lsl	x0, x0, x9
               	lsr	x3, x6, x3
               	orr	x0, x3, x0, lsl #1
               	and	x0, x0, x5
               	and	x3, x10, x7
               	orr	x3, x0, x3
               	and	x5, x10, x5
               	mvn	x0, x2
               	and	x6, x12, x0
               	and	x3, x3, x2
               	orr	x3, x6, x3
               	and	x0, x11, x0
               	and	x2, x5, x2
               	orr	x2, x0, x2
               	asr	x0, x8, #63
               	mvn	x0, x0
               	and	x3, x3, x0
               	and	x2, x2, x0
               	cmp	w8, #0x80
               	cset	x0, ge
               	neg	x0, x0
               	eor	x3, x3, x1
               	eor	x2, x2, x1
               	cmp	x3, x1
               	cset	x3, lo
               	sub	x2, x2, x1
               	sub	x2, x2, x3
               	eor	x1, x1, #0x7fffffffffffffff
               	bic	x2, x2, x0
               	and	x0, x1, x0
               	orr	x0, x2, x0
               	cmn	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x54               // =84
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	str	x0, [x1, #0x20]
               	adrp	x2, <page>
               	mov	x3, #0x10000000000000   // =4503599627370496
               	str	x3, [x2, #0x28]
               	ldr	x6, [x1, #0x20]
               	ldr	x8, [x2, #0x28]
               	clz	x5, x6
               	mov	x9, #0x40               // =64
               	sub	x3, x9, x5
               	and	x7, x5, #0x3f
               	mov	x5, #-0x1               // =-1
               	lsr	x7, x5, x7
               	cmp	w3, #0x0
               	cset	x10, ne
               	mul	x7, x7, x10
               	and	x7, x8, x7
               	cmp	x7, #0x0
               	cset	x11, ne
               	and	x7, x3, #0x3f
               	sub	x12, x4, x7
               	lsr	x10, x3, #6
               	neg	x10, x10
               	lsr	x14, x6, x7
               	lsl	x6, x6, x12
               	lsr	x7, x8, x7
               	orr	x6, x7, x6, lsl #1
               	bic	x6, x6, x10
               	and	x7, x14, x10
               	orr	x6, x6, x7
               	orr	x6, x6, x11
               	ucvtf	d0, x6
               	add	x3, x3, #0x3ff
               	lsl	x3, x3, #52
               	fmov	d1, x3
               	fmul	d0, d0, d1
               	fmov	x3, d0
               	asr	x12, x3, #63
               	and	x6, x3, #0x7fffffffffffffff
               	lsr	x6, x6, #52
               	sub	x7, x6, #0x3ff
               	and	x3, x3, #0xfffffffffffff
               	orr	x8, x3, #0x10000000000000
               	sub	x6, x6, #0x433
               	asr	x3, x6, #63
               	eor	x6, x6, x3
               	sub	x6, x6, x3
               	and	x10, x6, #0x7f
               	and	x6, x6, #0x3f
               	sub	x13, x4, x6
               	lsr	x10, x10, #6
               	neg	x10, x10
               	mvn	x11, x10
               	lsl	x14, x8, x6
               	and	x14, x14, x11
               	lsr	x15, x0, x6
               	lsl	x13, x0, x13
               	lsr	x6, x8, x6
               	orr	x6, x6, x13, lsl #1
               	and	x6, x6, x11
               	and	x8, x15, x10
               	orr	x6, x6, x8
               	bic	x8, x14, x3
               	and	x3, x6, x3
               	orr	x3, x8, x3
               	asr	x6, x7, #63
               	bic	x6, x3, x6
               	cmp	w7, #0x80
               	cset	x3, ge
               	neg	x3, x3
               	bic	x6, x6, x3
               	and	x3, x5, x3
               	orr	x3, x6, x3
               	bic	x3, x3, x12
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.eq	<addr>
               	mov	x0, #0x55               // =85
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, #0x5                // =5
               	str	x3, [x1, #0x20]
               	str	x0, [x2, #0x28]
               	ldr	x3, [x1, #0x20]
               	ldr	x7, [x2, #0x28]
               	clz	x6, x3
               	sub	x2, x9, x6
               	and	x6, x6, #0x3f
               	lsr	x6, x5, x6
               	cmp	w2, #0x0
               	cset	x8, ne
               	mul	x6, x6, x8
               	and	x6, x7, x6
               	cmp	x6, #0x0
               	cset	x9, ne
               	and	x6, x2, #0x3f
               	sub	x10, x4, x6
               	lsr	x8, x2, #6
               	neg	x8, x8
               	lsr	x12, x3, x6
               	lsl	x3, x3, x10
               	lsr	x6, x7, x6
               	orr	x3, x6, x3, lsl #1
               	bic	x3, x3, x8
               	and	x6, x12, x8
               	orr	x3, x3, x6
               	orr	x3, x3, x9
               	ucvtf	d0, x3
               	add	x2, x2, #0x3ff
               	lsl	x2, x2, #52
               	fmov	d1, x2
               	fmul	d0, d0, d1
               	fmov	x2, d0
               	asr	x9, x2, #63
               	and	x3, x2, #0x7fffffffffffffff
               	lsr	x3, x3, #52
               	sub	x6, x3, #0x3ff
               	and	x2, x2, #0xfffffffffffff
               	orr	x7, x2, #0x10000000000000
               	sub	x3, x3, #0x433
               	asr	x2, x3, #63
               	eor	x3, x3, x2
               	sub	x3, x3, x2
               	and	x8, x3, #0x7f
               	and	x3, x3, #0x3f
               	sub	x10, x4, x3
               	lsr	x4, x8, #6
               	neg	x4, x4
               	mvn	x8, x4
               	lsl	x11, x7, x3
               	lsr	x7, x7, x10
               	lsl	x10, x0, x3
               	orr	x7, x10, x7, lsr #1
               	and	x7, x7, x8
               	and	x4, x11, x4
               	orr	x4, x7, x4
               	lsr	x3, x0, x3
               	and	x3, x3, x8
               	bic	x4, x4, x2
               	and	x2, x3, x2
               	orr	x2, x4, x2
               	asr	x3, x6, #63
               	bic	x3, x2, x3
               	cmp	w6, #0x80
               	cset	x2, ge
               	neg	x2, x2
               	mvn	x4, x2
               	and	x2, x5, x2
               	and	x3, x3, x4
               	orr	x2, x3, x2
               	bic	x2, x2, x9
               	cmp	x2, #0x5
               	b.eq	<addr>
               	mov	x0, #0x56               // =86
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	x0, [x1, #0x20]
               	adrp	x2, <page>
               	mov	x0, #0x3                // =3
               	str	x0, [x2, #0x28]
               	adrp	x3, <page>
               	fmov	d0, #1.50000000
               	str	d0, [x3, #0x30]
               	ldr	x1, [x1, #0x20]
               	ldr	x5, [x2, #0x28]
               	clz	x4, x1
               	mov	x6, #0x40               // =64
               	sub	x0, x6, x4
               	and	x4, x4, #0x3f
               	mov	x7, #-0x1               // =-1
               	lsr	x4, x7, x4
               	cmp	w0, #0x0
               	cset	x8, ne
               	mul	x4, x4, x8
               	and	x4, x5, x4
               	cmp	x4, #0x0
               	cset	x10, ne
               	and	x4, x0, #0x3f
               	mov	x8, #0x3f               // =63
               	sub	x11, x8, x4
               	lsr	x9, x0, #6
               	neg	x9, x9
               	lsr	x13, x1, x4
               	lsl	x1, x1, x11
               	lsr	x4, x5, x4
               	orr	x1, x4, x1, lsl #1
               	bic	x1, x1, x9
               	and	x4, x13, x9
               	orr	x1, x1, x4
               	orr	x1, x1, x10
               	ucvtf	d0, x1
               	add	x0, x0, #0x3ff
               	lsl	x0, x0, #52
               	fmov	d1, x0
               	fmul	d0, d0, d1
               	ldr	d1, [x3, #0x30]
               	fadd	d0, d0, d1
               	fmov	x0, d0
               	mov	x17, #0x4012000000000000 // =4616752568008179712
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x57               // =87
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	ldr	x2, [x2, #0x28]
               	asr	x0, x1, #63
               	eor	x2, x2, x0
               	eor	x1, x1, x0
               	cmp	x2, x0
               	cset	x5, lo
               	sub	x4, x2, x0
               	sub	x1, x1, x0
               	sub	x1, x1, x5
               	and	x9, x0, #0x8000000000000000
               	clz	x2, x1
               	sub	x0, x6, x2
               	and	x2, x2, #0x3f
               	lsr	x2, x7, x2
               	cmp	w0, #0x0
               	cset	x5, ne
               	mul	x2, x2, x5
               	and	x2, x4, x2
               	cmp	x2, #0x0
               	cset	x6, ne
               	and	x2, x0, #0x3f
               	sub	x7, x8, x2
               	lsr	x5, x0, #6
               	neg	x5, x5
               	lsr	x10, x1, x2
               	lsl	x1, x1, x7
               	lsr	x2, x4, x2
               	orr	x1, x2, x1, lsl #1
               	bic	x1, x1, x5
               	and	x2, x10, x5
               	orr	x1, x1, x2
               	orr	x1, x1, x6
               	ucvtf	d0, x1
               	add	x0, x0, #0x3ff
               	orr	x0, x9, x0, lsl #52
               	fmov	d1, x0
               	fmul	d0, d0, d1
               	ldr	d1, [x3, #0x30]
               	fmul	d0, d0, d1
               	fmov	x0, d0
               	mov	x17, #0x4012000000000000 // =4616752568008179712
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x58               // =88
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x0
               	b	<addr>
               	mov	x0, x2
               	b	<addr>
