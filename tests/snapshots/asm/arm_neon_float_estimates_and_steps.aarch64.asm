
arm_neon_float_estimates_and_steps.aarch64:	file format elf64-littleaarch64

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

<f2u>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<u2f>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	w0, [sp, #0x8]
               	ldr	s0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	d8, d9, [sp, #-0x110]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x24, x25, [sp, #0x30]
               	stp	x26, x27, [sp, #0x40]
               	str	x28, [sp, #0x50]
               	stp	x29, x30, [sp, #0x100]
               	add	x29, sp, #0x100
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0xb0]
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0xa8]
               	b	<addr>
               	ldr	x16, [sp, #0xa8]
               	add	x16, x16, #0x1
               	str	x16, [sp, #0xa8]
               	ldr	x0, [sp, #0xa8]
               	cmp	w0, #0x2
               	b.ge	<addr>
               	add	x26, x0, #0x78
               	add	x16, x0, #0x3f2
               	str	x16, [sp, #0xb8]
               	lsl	x20, x26, #23
               	ldr	x17, [sp, #0xb0]
               	orr	x0, x20, x17, lsl #15
               	bl	<addr>
               	str	s0, [sp, #0xd8]
               	ldr	x16, [sp, #0xb0]
               	add	x21, x16, #0x1
               	lsl	x22, x21, #15
               	mov	x17, #0x1357            // =4951
               	orr	x0, x22, x17
               	orr	x0, x20, x0
               	bl	<addr>
               	str	s0, [sp, #0xdc]
               	mov	x0, #0x26ae             // =9902
               	ldr	x17, [sp, #0xb0]
               	orr	x0, x0, x17, lsl #15
               	orr	x0, x0, x26, lsl #23
               	bl	<addr>
               	str	s0, [sp, #0xe0]
               	mov	x17, #0x3a05            // =14853
               	orr	x0, x22, x17
               	orr	x0, x0, x26, lsl #23
               	bl	<addr>
               	str	s0, [sp, #0xe4]
               	ldr	x16, [sp, #0xb8]
               	lsl	x0, x16, #52
               	ldr	x17, [sp, #0xb0]
               	orr	x1, x0, x17, lsl #44
               	mov	x17, #0x6789            // =26505
               	movk	x17, #0x2345, lsl #16
               	movk	x17, #0x1, lsl #32
               	orr	x1, x1, x17
               	fmov	d3, x1
               	str	x1, [sp, #0xe8]
               	orr	x0, x0, x21, lsl #44
               	mov	x17, #0xcf12            // =53010
               	movk	x17, #0x468a, lsl #16
               	movk	x17, #0x2, lsl #32
               	orr	x0, x0, x17
               	fmov	d0, x0
               	str	x0, [sp, #0xf0]
               	ldur	q1, [sp, #0xd8]
               	mov	d2, v1.d[1]
               	mov	v3.d[1], v0.d[0]
               	frecpe	v4.4s, v1.4s
               	str	q4, [sp, #0x60]
               	frsqrte	v1.4s, v1.4s
               	str	q1, [sp, #0x70]
               	frecpe	v1.2s, v2.2s
               	str	d1, [sp, #0xc8]
               	frsqrte	v1.2s, v2.2s
               	str	d1, [sp, #0xd0]
               	frecpe	v1.2d, v3.2d
               	str	q1, [sp, #0x80]
               	frsqrte	v1.2d, v3.2d
               	str	q1, [sp, #0x90]
               	frecpe	d8, d0
               	frsqrte	d9, d0
               	mov	x20, #0x0               // =0
               	mov	x0, #0xfd               // =253
               	sub	x0, x0, x26
               	lsl	x23, x0, #23
               	and	x24, x26, #0x1
               	mov	x0, #0x17c              // =380
               	sub	x0, x0, x26
               	lsr	x0, x0, #1
               	lsl	x25, x0, #23
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x4
               	b.ge	<addr>
               	add	x0, sp, #0xd8
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	and	x0, x0, #0x7fffff
               	lsl	x21, x0, #29
               	add	x0, sp, #0x60
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	lsr	x1, x21, #44
               	orr	x22, x1, #0x100
               	lsl	x1, x22, #1
               	add	x1, x1, #0x1
               	mov	x2, #0x80000            // =524288
               	sdiv	w1, w2, w1
               	add	x1, x1, #0x1
               	ubfx	x1, x1, #1, #8
               	lsl	x1, x1, #44
               	orr	x1, x23, x1, lsr #29
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0x70
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	lsr	x1, x21, #45
               	orr	x1, x1, #0x80
               	cmp	x24, #0x0
               	csel	x1, x1, x22, ne
               	cmp	w1, #0x100
               	b.ge	<addr>
               	lsl	x1, x1, #1
               	add	x3, x1, #0x1
               	mov	x2, #0x200              // =512
               	add	x1, x2, #0x1
               	mul	x4, x3, x1
               	mul	x4, x4, x1
               	mov	x17, #0x10000000        // =268435456
               	cmp	x4, x17
               	b.ge	<addr>
               	mov	x2, x1
               	add	x1, x2, #0x1
               	mul	x4, x3, x1
               	mul	x4, x4, x1
               	mov	x17, #0x10000000        // =268435456
               	cmp	x4, x17
               	b.lt	<addr>
               	add	x1, x2, #0x1
               	add	x1, x1, x1, lsr #63
               	ubfx	x1, x1, #1, #8
               	lsl	x1, x1, #44
               	orr	x1, x25, x1, lsr #29
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	b	<addr>
               	asr	x1, x1, #1
               	lsl	x1, x1, #1
               	add	x1, x1, #0x1
               	lsl	x3, x1, #1
               	b	<addr>
               	mov	x20, #0x0               // =0
               	mov	x0, #0xfd               // =253
               	sub	x0, x0, x26
               	lsl	x23, x0, #23
               	and	x24, x26, #0x1
               	mov	x0, #0x17c              // =380
               	sub	x0, x0, x26
               	lsr	x0, x0, #1
               	lsl	x25, x0, #23
               	mov	x1, #0x7fd              // =2045
               	ldr	x0, [sp, #0xb8]
               	sub	x1, x1, x0
               	lsl	x26, x1, #52
               	and	x27, x0, #0x1
               	mov	x1, #0xbfc              // =3068
               	sub	x0, x1, x0
               	lsr	x0, x0, #1
               	lsl	x28, x0, #52
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x2
               	b.ge	<addr>
               	add	x0, sp, #0xd8
               	add	x1, x20, #0x2
               	ldr	s0, [x0, x1, lsl #2]
               	bl	<addr>
               	and	x0, x0, #0x7fffff
               	lsl	x21, x0, #29
               	add	x0, sp, #0xc8
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	lsr	x1, x21, #44
               	orr	x22, x1, #0x100
               	lsl	x1, x22, #1
               	add	x1, x1, #0x1
               	mov	x2, #0x80000            // =524288
               	sdiv	w1, w2, w1
               	add	x1, x1, #0x1
               	ubfx	x1, x1, #1, #8
               	lsl	x1, x1, #44
               	orr	x1, x23, x1, lsr #29
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0xd0
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	lsr	x1, x21, #45
               	orr	x1, x1, #0x80
               	cmp	x24, #0x0
               	csel	x1, x1, x22, ne
               	cmp	w1, #0x100
               	b.ge	<addr>
               	lsl	x1, x1, #1
               	add	x3, x1, #0x1
               	mov	x2, #0x200              // =512
               	add	x1, x2, #0x1
               	mul	x4, x3, x1
               	mul	x4, x4, x1
               	mov	x17, #0x10000000        // =268435456
               	cmp	x4, x17
               	b.ge	<addr>
               	mov	x2, x1
               	add	x1, x2, #0x1
               	mul	x4, x3, x1
               	mul	x4, x4, x1
               	mov	x17, #0x10000000        // =268435456
               	cmp	x4, x17
               	b.lt	<addr>
               	add	x1, x2, #0x1
               	add	x1, x1, x1, lsr #63
               	ubfx	x1, x1, #1, #8
               	lsl	x1, x1, #44
               	orr	x1, x25, x1, lsr #29
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0xe8
               	ldr	d0, [x0, x20, lsl #3]
               	fmov	x0, d0
               	and	x0, x0, #0xfffffffffffff
               	add	x1, sp, #0x80
               	ldr	d0, [x1, x20, lsl #3]
               	fmov	x2, d0
               	lsr	x1, x0, #44
               	orr	x1, x1, #0x100
               	lsl	x3, x1, #1
               	add	x3, x3, #0x1
               	mov	x4, #0x80000            // =524288
               	sdiv	w3, w4, w3
               	add	x3, x3, #0x1
               	ubfx	x3, x3, #1, #8
               	orr	x3, x26, x3, lsl #44
               	cmp	x2, x3
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x1
               	str	w3, [x2, #0x20]
               	add	x2, sp, #0x90
               	ldr	d0, [x2, x20, lsl #3]
               	fmov	x4, d0
               	lsr	x0, x0, #45
               	orr	x0, x0, #0x80
               	cmp	x27, #0x0
               	csel	x0, x0, x1, ne
               	cmp	w0, #0x100
               	b.ge	<addr>
               	lsl	x0, x0, #1
               	add	x2, x0, #0x1
               	mov	x1, #0x200              // =512
               	add	x0, x1, #0x1
               	mul	x3, x2, x0
               	mul	x3, x3, x0
               	mov	x17, #0x10000000        // =268435456
               	cmp	x3, x17
               	b.ge	<addr>
               	mov	x1, x0
               	add	x0, x1, #0x1
               	mul	x3, x2, x0
               	mul	x3, x3, x0
               	mov	x17, #0x10000000        // =268435456
               	cmp	x3, x17
               	b.lt	<addr>
               	add	x0, x1, #0x1
               	add	x0, x0, x0, lsr #63
               	ubfx	x0, x0, #1, #8
               	orr	x0, x28, x0, lsl #44
               	cmp	x4, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	b	<addr>
               	asr	x0, x0, #1
               	lsl	x0, x0, #1
               	add	x0, x0, #0x1
               	lsl	x2, x0, #1
               	b	<addr>
               	asr	x1, x1, #1
               	lsl	x1, x1, #1
               	add	x1, x1, #0x1
               	lsl	x3, x1, #1
               	b	<addr>
               	ldr	d0, [sp, #0xf0]
               	fmov	x0, d0
               	and	x0, x0, #0xfffffffffffff
               	fmov	x2, d8
               	lsr	x1, x0, #44
               	orr	x1, x1, #0x100
               	mov	x3, #0x7fd              // =2045
               	ldr	x17, [sp, #0xb8]
               	sub	x3, x3, x17
               	lsl	x4, x1, #1
               	add	x4, x4, #0x1
               	mov	x5, #0x80000            // =524288
               	sdiv	w4, w5, w4
               	add	x4, x4, #0x1
               	ubfx	x4, x4, #1, #8
               	lsl	x3, x3, #52
               	orr	x3, x3, x4, lsl #44
               	cmp	x2, x3
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x1
               	str	w3, [x2, #0x20]
               	fmov	x4, d9
               	lsr	x0, x0, #45
               	orr	x0, x0, #0x80
               	ldr	x16, [sp, #0xb8]
               	tst	x16, #0x1
               	csel	x0, x0, x1, ne
               	mov	x1, #0xbfc              // =3068
               	ldr	x17, [sp, #0xb8]
               	sub	x1, x1, x17
               	lsr	x5, x1, #1
               	cmp	w0, #0x100
               	b.ge	<addr>
               	lsl	x0, x0, #1
               	add	x2, x0, #0x1
               	mov	x1, #0x200              // =512
               	add	x0, x1, #0x1
               	mul	x3, x2, x0
               	mul	x3, x3, x0
               	mov	x17, #0x10000000        // =268435456
               	cmp	x3, x17
               	b.ge	<addr>
               	mov	x1, x0
               	add	x0, x1, #0x1
               	mul	x3, x2, x0
               	mul	x3, x3, x0
               	mov	x17, #0x10000000        // =268435456
               	cmp	x3, x17
               	b.lt	<addr>
               	add	x0, x1, #0x1
               	add	x0, x0, x0, lsr #63
               	ubfx	x0, x0, #1, #8
               	lsl	x1, x5, #52
               	orr	x0, x1, x0, lsl #44
               	cmp	x4, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	b	<addr>
               	asr	x0, x0, #1
               	lsl	x0, x0, #1
               	add	x0, x0, #0x1
               	lsl	x2, x0, #1
               	b	<addr>
               	ldr	x16, [sp, #0xb0]
               	add	x16, x16, #0x2
               	str	x16, [sp, #0xb0]
               	ldr	x16, [sp, #0xb0]
               	cmp	w16, #0x100
               	b.lt	<addr>
               	adrp	x16, <addr>
               	ldr	q0, [x16, #0x90]
               	frecpe	v1.4s, v0.4s
               	frsqrte	v16.4s, v0.4s
               	str	q16, [sp, #0xb0]
               	fmov	s0, s1
               	str	q1, [sp, #0xa0]
               	bl	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	q16, [sp, #0xa0]
               	mov	s0, v16.s[1]
               	bl	<addr>
               	cmn	w0, #0x800, lsl #12     // =0x800000
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	q16, [sp, #0xa0]
               	mov	s0, v16.s[2]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldr	q16, [sp, #0xa0]
               	mov	s0, v16.s[3]
               	bl	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	cmp	w0, w17
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <addr>
               	ldr	d0, [x0, #0x20]
               	frecpe	v0.2s, v0.2s
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <addr>
               	ldr	d0, [x0, #0x28]
               	frecpe	v0.2s, v0.2s
               	mov	s0, v0.s[1]
               	bl	<addr>
               	orr	x0, x0, #0x80000000
               	cmp	w20, w0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	q16, [sp, #0xb0]
               	fmov	s0, s16
               	bl	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	q16, [sp, #0xb0]
               	mov	s0, v16.s[1]
               	bl	<addr>
               	cmn	w0, #0x800, lsl #12     // =0x800000
               	b.ne	<addr>
               	ldr	q16, [sp, #0xb0]
               	mov	s0, v16.s[2]
               	bl	<addr>
               	cbz	w0, <addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	ldr	q16, [sp, #0xb0]
               	mov	s0, v16.s[3]
               	str	s0, [sp, #0xf0]
               	ldr	w0, [sp, #0xf0]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	frsqrte	v0.2d, v0.2d
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.hi	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	q1, [x1]
               	frecps	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x80]
               	frsqrts	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x90]
               	fmov	d2, d0
               	fmov	d3, d1
               	frecps	v2.2s, v2.2s, v3.2s
               	add	x4, sp, #0xe0
               	str	d2, [sp, #0xe0]
               	mov	d0, v0.d[1]
               	mov	d1, v1.d[1]
               	frsqrts	v0.2s, v0.2s, v1.2s
               	add	x5, sp, #0xf0
               	str	d0, [sp, #0xf0]
               	ldr	s0, [sp, #0x80]
               	ldr	s1, [x0]
               	fneg	s2, s1
               	ldr	s3, [x1]
               	fmov	s1, #2.00000000
               	fmadd	s2, s2, s3, s1
               	fcmp	s0, s2
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x4
               	str	w3, [x2, #0x20]
               	ldr	s0, [sp, #0x90]
               	ldr	s2, [x0]
               	fneg	s3, s2
               	ldr	s4, [x1]
               	fmov	s2, #3.00000000
               	fmadd	s4, s3, s4, s2
               	fmov	s3, #0.50000000
               	fmul	s4, s4, s3
               	fcmp	s0, s4
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x8
               	str	w3, [x2, #0x20]
               	ldr	s0, [sp, #0x84]
               	ldr	s4, [x0, #0x4]
               	fneg	s4, s4
               	ldr	s5, [x1, #0x4]
               	fmadd	s4, s4, s5, s1
               	fcmp	s0, s4
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x4
               	str	w3, [x2, #0x20]
               	ldr	s0, [sp, #0x94]
               	ldr	s4, [x0, #0x4]
               	fneg	s4, s4
               	ldr	s5, [x1, #0x4]
               	fmadd	s4, s4, s5, s2
               	fmul	s4, s4, s3
               	fcmp	s0, s4
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x8
               	str	w3, [x2, #0x20]
               	ldr	s0, [sp, #0x88]
               	ldr	s4, [x0, #0x8]
               	fneg	s4, s4
               	ldr	s5, [x1, #0x8]
               	fmadd	s4, s4, s5, s1
               	fcmp	s0, s4
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x4
               	str	w3, [x2, #0x20]
               	ldr	s0, [sp, #0x98]
               	ldr	s4, [x0, #0x8]
               	fneg	s4, s4
               	ldr	s5, [x1, #0x8]
               	fmadd	s4, s4, s5, s2
               	fmul	s4, s4, s3
               	fcmp	s0, s4
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x8
               	str	w3, [x2, #0x20]
               	ldr	s0, [sp, #0x8c]
               	ldr	s4, [x0, #0xc]
               	fneg	s4, s4
               	ldr	s5, [x1, #0xc]
               	fmadd	s4, s4, s5, s1
               	fcmp	s0, s4
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x4
               	str	w3, [x2, #0x20]
               	ldr	s0, [sp, #0x9c]
               	ldr	s4, [x0, #0xc]
               	fneg	s4, s4
               	ldr	s5, [x1, #0xc]
               	fmadd	s4, s4, s5, s2
               	fmul	s4, s4, s3
               	fcmp	s0, s4
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x8
               	str	w3, [x2, #0x20]
               	movi	d0, #0000000000000000
               	adrp	x3, <page>
               	b	<addr>
               	smov	x2, v0.s[0]
               	add	x2, x2, #0x1
               	mov	v0.s[0], w2
               	smov	x2, v0.s[0]
               	cmp	x2, #0x2
               	b.ge	<addr>
               	smov	x2, v0.s[0]
               	ldr	s4, [x4, x2, lsl #2]
               	ldr	s5, [x0, x2, lsl #2]
               	fneg	s5, s5
               	ldr	s6, [x1, x2, lsl #2]
               	fmadd	s5, s5, s6, s1
               	fcmp	s4, s5
               	b.eq	<addr>
               	ldrsw	x2, [x3, #0x20]
               	orr	x2, x2, #0x4
               	str	w2, [x3, #0x20]
               	smov	x2, v0.s[0]
               	ldr	s4, [x5, x2, lsl #2]
               	add	x2, x2, #0x2
               	ldr	s5, [x0, w2, sxtw #2]
               	fneg	s5, s5
               	ldr	s6, [x1, w2, sxtw #2]
               	fmadd	s5, s5, s6, s2
               	fmul	s5, s5, s3
               	fcmp	s4, s5
               	b.eq	<addr>
               	ldrsw	x2, [x3, #0x20]
               	orr	x2, x2, #0x8
               	str	w2, [x3, #0x20]
               	b	<addr>
               	add	x0, sp, #0x60
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x70
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [x0]
               	frecps	v1.2d, v0.2d, v1.2d
               	str	q1, [sp, #0x80]
               	ldr	q1, [sp, #0x70]
               	frsqrts	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x90]
               	ldr	d2, [sp, #0x80]
               	fneg	d3, d0
               	fmov	d0, #2.00000000
               	fmadd	d1, d3, d1, d0
               	fcmp	d2, d1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x4
               	str	w1, [x0, #0x20]
               	ldr	d1, [sp, #0x90]
               	ldr	d2, [sp, #0x60]
               	fneg	d3, d2
               	ldr	d4, [sp, #0x70]
               	fmov	d2, #3.00000000
               	fmadd	d4, d3, d4, d2
               	fmov	d3, #0.50000000
               	fmul	d4, d4, d3
               	fcmp	d1, d4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x8
               	str	w1, [x0, #0x20]
               	ldr	d1, [sp, #0x88]
               	ldr	d4, [sp, #0x68]
               	fneg	d4, d4
               	ldr	d5, [sp, #0x78]
               	fmadd	d4, d4, d5, d0
               	fcmp	d1, d4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x4
               	str	w1, [x0, #0x20]
               	ldr	d1, [sp, #0x98]
               	ldr	d4, [sp, #0x68]
               	fneg	d4, d4
               	ldr	d5, [sp, #0x78]
               	fmadd	d4, d4, d5, d2
               	fmul	d4, d4, d3
               	fcmp	d1, d4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x8
               	str	w1, [x0, #0x20]
               	adrp	x0, <addr>
               	ldr	d4, [x0, #0x60]
               	adrp	x0, <addr>
               	ldr	d1, [x0, #0x68]
               	frecps	d6, d4, d1
               	fneg	d5, d4
               	fmadd	d7, d5, d1, d0
               	fcmp	d6, d7
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x4
               	str	w1, [x0, #0x20]
               	frsqrts	d4, d4, d1
               	fmadd	d1, d5, d1, d2
               	fmul	d1, d1, d3
               	fcmp	d4, d1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x8
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s1, w16
               	dup	v1.4s, v1.s[0]
               	movi	v2.2d, #0000000000000000
               	frecps	v3.4s, v1.4s, v2.4s
               	mov	s4, v3.s[1]
               	fmov	s3, #2.00000000
               	fcmp	s4, s3
               	b.ne	<addr>
               	frecps	v4.4s, v2.4s, v1.4s
               	mov	s4, v4.s[2]
               	fcmp	s4, s3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x4
               	str	w1, [x0, #0x20]
               	frsqrts	v3.4s, v1.4s, v2.4s
               	mov	s4, v3.s[1]
               	fmov	s3, #1.50000000
               	fcmp	s4, s3
               	b.ne	<addr>
               	frsqrts	v1.4s, v2.4s, v1.4s
               	mov	s1, v1.s[3]
               	fcmp	s1, s3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x8
               	str	w1, [x0, #0x20]
               	mov	x0, #0x7ff0000000000000 // =9218868437227405312
               	mov	x1, #0x0                // =0
               	fmov	d16, x0
               	fmov	d17, x1
               	frecps	d1, d16, d17
               	fcmp	d1, d0
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x4
               	str	w3, [x2, #0x20]
               	fmov	d16, x1
               	fmov	d17, x0
               	frsqrts	d0, d16, d17
               	fmov	d1, #1.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x8
               	str	w1, [x0, #0x20]
               	add	x1, sp, #0x70
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [x0]
               	frecpe	v0.4s, v0.4s
               	str	q0, [sp, #0x80]
               	ldr	q1, [sp, #0x70]
               	frecps	v1.4s, v1.4s, v0.4s
               	fmul	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x80]
               	ldr	q1, [sp, #0x70]
               	frecps	v1.4s, v1.4s, v0.4s
               	fmul	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x80]
               	ldr	q0, [sp, #0x70]
               	frsqrte	v1.4s, v0.4s
               	fmul	v2.4s, v0.4s, v1.4s
               	frsqrts	v2.4s, v2.4s, v1.4s
               	fmul	v1.4s, v1.4s, v2.4s
               	fmul	v2.4s, v0.4s, v1.4s
               	frsqrts	v2.4s, v2.4s, v1.4s
               	fmul	v1.4s, v1.4s, v2.4s
               	str	q1, [sp, #0x90]
               	ldr	s1, [sp, #0x80]
               	fmov	s2, s0
               	fmov	s0, #1.00000000
               	fnmsub	s1, s1, s2, s0
               	fabs	s2, s1
               	adrp	x16, <addr>
               	ldr	s1, [x16, #0x80]
               	fcmpe	s2, s1
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x10
               	str	w1, [x0, #0x20]
               	ldr	s2, [sp, #0x90]
               	fmul	s2, s2, s2
               	ldr	s3, [sp, #0x70]
               	fnmsub	s2, s2, s3, s0
               	fabs	s3, s2
               	adrp	x16, <addr>
               	ldr	s2, [x16, #0x84]
               	fcmpe	s3, s2
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x10
               	str	w1, [x0, #0x20]
               	ldr	s3, [sp, #0x84]
               	ldr	s4, [sp, #0x74]
               	fnmsub	s3, s3, s4, s0
               	fabs	s3, s3
               	fcmpe	s3, s1
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x10
               	str	w1, [x0, #0x20]
               	ldr	s3, [sp, #0x94]
               	fmul	s3, s3, s3
               	ldr	s4, [sp, #0x74]
               	fnmsub	s3, s3, s4, s0
               	fabs	s3, s3
               	fcmpe	s3, s2
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x10
               	str	w1, [x0, #0x20]
               	ldr	s3, [sp, #0x88]
               	ldr	s4, [sp, #0x78]
               	fnmsub	s3, s3, s4, s0
               	fabs	s3, s3
               	fcmpe	s3, s1
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x10
               	str	w1, [x0, #0x20]
               	ldr	s3, [sp, #0x98]
               	fmul	s3, s3, s3
               	ldr	s4, [sp, #0x78]
               	fnmsub	s3, s3, s4, s0
               	fabs	s3, s3
               	fcmpe	s3, s2
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x10
               	str	w1, [x0, #0x20]
               	ldr	s3, [sp, #0x8c]
               	ldr	s4, [sp, #0x7c]
               	fnmsub	s3, s3, s4, s0
               	fabs	s3, s3
               	fcmpe	s3, s1
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x10
               	str	w1, [x0, #0x20]
               	ldr	s1, [sp, #0x9c]
               	fmul	s1, s1, s1
               	ldr	s3, [sp, #0x7c]
               	fnmsub	s0, s1, s3, s0
               	fabs	s0, s0
               	fcmpe	s0, s2
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x10
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	ldp	x29, x30, [sp, #0x100]
               	ldr	x28, [sp, #0x50]
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x110
               	ret
