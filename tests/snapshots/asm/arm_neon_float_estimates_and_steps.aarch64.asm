
arm_neon_float_estimates_and_steps.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<f2u>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	stur	s0, [x29, #-0x8]
               	ldur	w0, [x29, #-0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<u2f>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	stur	w0, [x29, #-0x8]
               	ldur	s0, [x29, #-0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	d8, d9, [sp, #-0x100]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x24, x25, [sp, #0x30]
               	stp	x26, x27, [sp, #0x40]
               	str	x28, [sp, #0x50]
               	stp	x29, x30, [sp, #0xf0]
               	add	x29, sp, #0xf0
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0xb8]
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0xb0]
               	b	<addr>
               	ldr	x16, [sp, #0xb0]
               	add	x16, x16, #0x1
               	str	x16, [sp, #0xb0]
               	ldr	x0, [sp, #0xb0]
               	cmp	w0, #0x2
               	b.ge	<addr>
               	add	x25, x0, #0x78
               	add	x28, x0, #0x3f2
               	lsl	x20, x25, #23
               	ldr	x17, [sp, #0xb8]
               	orr	x0, x20, x17, lsl #15
               	bl	<addr>
               	stur	s0, [x29, #-0x20]
               	ldr	x16, [sp, #0xb8]
               	add	x21, x16, #0x1
               	mov	x0, #0x1357             // =4951
               	orr	x0, x0, x21, lsl #15
               	orr	x0, x20, x0
               	bl	<addr>
               	stur	s0, [x29, #-0x1c]
               	mov	x0, #0x26ae             // =9902
               	ldr	x17, [sp, #0xb8]
               	orr	x0, x0, x17, lsl #15
               	orr	x0, x20, x0
               	bl	<addr>
               	stur	s0, [x29, #-0x18]
               	mov	x0, #0x3a05             // =14853
               	orr	x0, x0, x21, lsl #15
               	orr	x0, x0, x25, lsl #23
               	bl	<addr>
               	stur	s0, [x29, #-0x14]
               	lsl	x0, x28, #52
               	ldr	x1, [sp, #0xb8]
               	orr	x2, x0, x1, lsl #44
               	mov	x17, #0x6789            // =26505
               	movk	x17, #0x2345, lsl #16
               	movk	x17, #0x1, lsl #32
               	orr	x2, x2, x17
               	fmov	d3, x2
               	stur	x2, [x29, #-0x10]
               	add	x1, x1, #0x1
               	orr	x0, x0, x1, lsl #44
               	mov	x17, #0xcf12            // =53010
               	movk	x17, #0x468a, lsl #16
               	movk	x17, #0x2, lsl #32
               	orr	x0, x0, x17
               	fmov	d0, x0
               	stur	x0, [x29, #-0x8]
               	ldur	q1, [x29, #-0x20]
               	mov	d2, v1.d[1]
               	mov	v3.d[1], v0.d[0]
               	frecpe	v4.4s, v1.4s
               	stur	q4, [x29, #-0x90]
               	frsqrte	v1.4s, v1.4s
               	stur	q1, [x29, #-0x80]
               	frecpe	v1.2s, v2.2s
               	stur	d1, [x29, #-0x30]
               	frsqrte	v1.2s, v2.2s
               	stur	d1, [x29, #-0x28]
               	frecpe	v1.2d, v3.2d
               	stur	q1, [x29, #-0x70]
               	frsqrte	v1.2d, v3.2d
               	stur	q1, [x29, #-0x60]
               	frecpe	d8, d0
               	frsqrte	d9, d0
               	mov	x20, #0x0               // =0
               	mov	x0, #0xfd               // =253
               	sub	x0, x0, x25
               	lsl	x22, x0, #23
               	and	x23, x25, #0x1
               	mov	x0, #0x17c              // =380
               	sub	x0, x0, x25
               	lsr	x0, x0, #1
               	lsl	x24, x0, #23
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x4
               	b.ge	<addr>
               	sub	x0, x29, #0x20
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	and	x0, x0, #0x7fffff
               	lsl	x21, x0, #29
               	sub	x0, x29, #0x90
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	lsr	x1, x21, #44
               	orr	x1, x1, #0x100
               	lsl	x1, x1, #1
               	add	x1, x1, #0x1
               	mov	x2, #0x80000            // =524288
               	sdiv	w1, w2, w1
               	add	x1, x1, #0x1
               	ubfx	x1, x1, #1, #8
               	lsl	x1, x1, #44
               	orr	x1, x22, x1, lsr #29
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	sub	x0, x29, #0x80
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	lsr	x1, x21, #45
               	orr	x1, x1, #0x80
               	lsr	x2, x21, #44
               	orr	x2, x2, #0x100
               	cmp	x23, #0x0
               	csel	x1, x1, x2, ne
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
               	orr	x1, x24, x1, lsr #29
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
               	sub	x0, x0, x25
               	lsl	x22, x0, #23
               	and	x23, x25, #0x1
               	mov	x0, #0x17c              // =380
               	sub	x0, x0, x25
               	lsr	x0, x0, #1
               	lsl	x24, x0, #23
               	mov	x0, #0x7fd              // =2045
               	sub	x0, x0, x28
               	lsl	x25, x0, #52
               	and	x26, x28, #0x1
               	mov	x0, #0xbfc              // =3068
               	sub	x0, x0, x28
               	lsr	x0, x0, #1
               	lsl	x27, x0, #52
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x2
               	b.ge	<addr>
               	sub	x0, x29, #0x20
               	add	x1, x20, #0x2
               	ldr	s0, [x0, x1, lsl #2]
               	bl	<addr>
               	and	x0, x0, #0x7fffff
               	lsl	x21, x0, #29
               	sub	x0, x29, #0x30
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	lsr	x1, x21, #44
               	orr	x1, x1, #0x100
               	lsl	x1, x1, #1
               	add	x1, x1, #0x1
               	mov	x2, #0x80000            // =524288
               	sdiv	w1, w2, w1
               	add	x1, x1, #0x1
               	ubfx	x1, x1, #1, #8
               	lsl	x1, x1, #44
               	orr	x1, x22, x1, lsr #29
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	sub	x0, x29, #0x28
               	ldr	s0, [x0, x20, lsl #2]
               	bl	<addr>
               	lsr	x1, x21, #45
               	orr	x1, x1, #0x80
               	lsr	x2, x21, #44
               	orr	x2, x2, #0x100
               	cmp	x23, #0x0
               	csel	x1, x1, x2, ne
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
               	orr	x1, x24, x1, lsr #29
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	sub	x0, x29, #0x10
               	ldr	d0, [x0, x20, lsl #3]
               	fmov	x0, d0
               	and	x0, x0, #0xfffffffffffff
               	sub	x1, x29, #0x70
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
               	orr	x3, x25, x3, lsl #44
               	cmp	x2, x3
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x1
               	str	w3, [x2, #0x20]
               	sub	x2, x29, #0x60
               	ldr	d0, [x2, x20, lsl #3]
               	fmov	x4, d0
               	lsr	x0, x0, #45
               	orr	x0, x0, #0x80
               	cmp	x26, #0x0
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
               	orr	x0, x27, x0, lsl #44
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
               	ldur	d0, [x29, #-0x8]
               	fmov	x0, d0
               	and	x0, x0, #0xfffffffffffff
               	fmov	x2, d8
               	lsr	x1, x0, #44
               	orr	x1, x1, #0x100
               	mov	x3, #0x7fd              // =2045
               	sub	x3, x3, x28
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
               	tst	x28, #0x1
               	csel	x0, x0, x1, ne
               	mov	x1, #0xbfc              // =3068
               	sub	x1, x1, x28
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
               	ldr	x16, [sp, #0xb8]
               	add	x16, x16, #0x2
               	str	x16, [sp, #0xb8]
               	ldr	x16, [sp, #0xb8]
               	cmp	w16, #0x100
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	fmov	d17, x0
               	fmov	s0, s17
               	mov	x0, #0x80000000         // =2147483648
               	fmov	d17, x0
               	mov	v0.s[1], v17.s[0]
               	mov	x0, #0x7f800000         // =2139095040
               	fmov	d17, x0
               	mov	v0.s[2], v17.s[0]
               	mov	x0, #0xff800000         // =4286578688
               	fmov	d17, x0
               	mov	v0.s[3], v17.s[0]
               	frecpe	v1.4s, v0.4s
               	frsqrte	v16.4s, v0.4s
               	str	q16, [sp, #0xb0]
               	mov	s0, v1.s[0]
               	str	q1, [sp, #0xa0]
               	bl	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	q16, [sp, #0xa0]
               	mov	s0, v16.s[1]
               	bl	<addr>
               	mov	x17, #0xff800000        // =4286578688
               	cmp	w0, w17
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
               	mov	s0, v16.s[0]
               	bl	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	q16, [sp, #0xb0]
               	mov	s0, v16.s[1]
               	bl	<addr>
               	mov	x17, #0xff800000        // =4286578688
               	cmp	w0, w17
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
               	stur	s0, [x29, #-0x8]
               	ldur	w0, [x29, #-0x8]
               	ubfx	x1, x0, #23, #8
               	and	x0, x0, #0x7fffff
               	cbnz	w1, <addr>
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cbnz	w0, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	frsqrte	v0.2d, v0.2d
               	fmov	x0, d0
               	ubfx	x1, x0, #52, #11
               	and	x0, x0, #0xfffffffffffff
               	cbnz	w1, <addr>
               	cmp	x0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cbz	w0, <addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	q0, [x1]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldr	q1, [x2]
               	frecps	v2.4s, v0.4s, v1.4s
               	sub	x4, x29, #0x70
               	stur	q2, [x29, #-0x70]
               	frsqrts	v2.4s, v0.4s, v1.4s
               	sub	x5, x29, #0x60
               	stur	q2, [x29, #-0x60]
               	mov	d2, v0.d[0]
               	mov	d3, v1.d[0]
               	frecps	v2.2s, v2.2s, v3.2s
               	sub	x6, x29, #0x18
               	stur	d2, [x29, #-0x18]
               	mov	d0, v0.d[1]
               	mov	d1, v1.d[1]
               	frsqrts	v0.2s, v0.2s, v1.2s
               	sub	x7, x29, #0x8
               	stur	d0, [x29, #-0x8]
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.ge	<addr>
               	ldr	s0, [x4, x0, lsl #2]
               	ldr	s1, [x1, x0, lsl #2]
               	fneg	s1, s1
               	ldr	s2, [x2, x0, lsl #2]
               	fmov	s3, #2.00000000
               	fmadd	s1, s1, s2, s3
               	fcmp	s0, s1
               	b.eq	<addr>
               	ldrsw	x8, [x3, #0x20]
               	orr	x8, x8, #0x4
               	str	w8, [x3, #0x20]
               	ldr	s0, [x5, x0, lsl #2]
               	ldr	s1, [x1, x0, lsl #2]
               	fneg	s1, s1
               	ldr	s2, [x2, x0, lsl #2]
               	fmov	s3, #3.00000000
               	fmadd	s1, s1, s2, s3
               	fmov	s2, #0.50000000
               	fmul	s1, s1, s2
               	fcmp	s0, s1
               	b.eq	<addr>
               	ldrsw	x8, [x3, #0x20]
               	orr	x8, x8, #0x8
               	str	w8, [x3, #0x20]
               	b	<addr>
               	movi	d0, #0000000000000000
               	adrp	x3, <page>
               	b	<addr>
               	smov	x0, v0.s[0]
               	add	x0, x0, #0x1
               	mov	v0.s[0], w0
               	smov	x0, v0.s[0]
               	cmp	x0, #0x2
               	b.ge	<addr>
               	smov	x0, v0.s[0]
               	ldr	s1, [x6, x0, lsl #2]
               	ldr	s2, [x1, x0, lsl #2]
               	fneg	s2, s2
               	ldr	s3, [x2, x0, lsl #2]
               	fmov	s4, #2.00000000
               	fmadd	s2, s2, s3, s4
               	fcmp	s1, s2
               	b.eq	<addr>
               	ldrsw	x0, [x3, #0x20]
               	orr	x0, x0, #0x4
               	str	w0, [x3, #0x20]
               	smov	x0, v0.s[0]
               	ldr	s1, [x7, x0, lsl #2]
               	add	x0, x0, #0x2
               	ldr	s2, [x1, w0, sxtw #2]
               	fneg	s2, s2
               	ldr	s3, [x2, w0, sxtw #2]
               	fmov	s4, #3.00000000
               	fmadd	s2, s2, s3, s4
               	fmov	s3, #0.50000000
               	fmul	s2, s2, s3
               	fcmp	s1, s2
               	b.eq	<addr>
               	ldrsw	x0, [x3, #0x20]
               	orr	x0, x0, #0x8
               	str	w0, [x3, #0x20]
               	b	<addr>
               	sub	x1, x29, #0x90
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x2, x29, #0x80
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldur	q0, [x29, #-0x90]
               	ldr	q1, [x0]
               	frecps	v1.2d, v0.2d, v1.2d
               	sub	x4, x29, #0x70
               	stur	q1, [x29, #-0x70]
               	ldur	q1, [x29, #-0x80]
               	frsqrts	v0.2d, v0.2d, v1.2d
               	sub	x5, x29, #0x60
               	stur	q0, [x29, #-0x60]
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.ge	<addr>
               	ldr	d0, [x4, x0, lsl #3]
               	ldr	d1, [x1, x0, lsl #3]
               	fneg	d1, d1
               	ldr	d2, [x2, x0, lsl #3]
               	fmov	d3, #2.00000000
               	fmadd	d1, d1, d2, d3
               	fcmp	d0, d1
               	b.eq	<addr>
               	ldrsw	x6, [x3, #0x20]
               	orr	x6, x6, #0x4
               	str	w6, [x3, #0x20]
               	ldr	d0, [x5, x0, lsl #3]
               	ldr	d1, [x1, x0, lsl #3]
               	fneg	d1, d1
               	ldr	d2, [x2, x0, lsl #3]
               	fmov	d3, #3.00000000
               	fmadd	d1, d1, d2, d3
               	fmov	d2, #0.50000000
               	fmul	d1, d1, d2
               	fcmp	d0, d1
               	b.eq	<addr>
               	ldrsw	x6, [x3, #0x20]
               	orr	x6, x6, #0x8
               	str	w6, [x3, #0x20]
               	b	<addr>
               	adrp	x0, <addr>
               	ldr	d1, [x0, #0x60]
               	adrp	x0, <addr>
               	ldr	d0, [x0, #0x68]
               	frecps	d4, d1, d0
               	fneg	d2, d1
               	fmov	d3, #2.00000000
               	fmadd	d5, d2, d0, d3
               	fcmp	d4, d5
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x4
               	str	w1, [x0, #0x20]
               	frsqrts	d1, d1, d0
               	fmov	d4, #3.00000000
               	fmadd	d0, d2, d0, d4
               	fmov	d2, #0.50000000
               	fmul	d0, d0, d2
               	fcmp	d1, d0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x8
               	str	w1, [x0, #0x20]
               	mov	x0, #0x7f800000         // =2139095040
               	fmov	d17, x0
               	dup	v0.4s, v17.s[0]
               	mov	x0, #0x0                // =0
               	fmov	d17, x0
               	dup	v1.4s, v17.s[0]
               	frecps	v2.4s, v0.4s, v1.4s
               	mov	s4, v2.s[1]
               	fmov	s2, #2.00000000
               	fcmp	s4, s2
               	b.ne	<addr>
               	frecps	v4.4s, v1.4s, v0.4s
               	mov	s4, v4.s[2]
               	fcmp	s4, s2
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x4
               	str	w1, [x0, #0x20]
               	frsqrts	v2.4s, v0.4s, v1.4s
               	mov	s4, v2.s[1]
               	fmov	s2, #1.50000000
               	fcmp	s4, s2
               	b.ne	<addr>
               	frsqrts	v0.4s, v1.4s, v0.4s
               	mov	s0, v0.s[3]
               	fcmp	s0, s2
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x8
               	str	w1, [x0, #0x20]
               	mov	x1, #0x7ff0000000000000 // =9218868437227405312
               	mov	x0, #0x0                // =0
               	fmov	d16, x1
               	fmov	d17, x0
               	frecps	d0, d16, d17
               	fcmp	d0, d3
               	b.eq	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x4
               	str	w3, [x2, #0x20]
               	fmov	d16, x0
               	fmov	d17, x1
               	frsqrts	d0, d16, d17
               	fmov	d1, #1.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x20]
               	orr	x2, x2, #0x8
               	str	w2, [x1, #0x20]
               	sub	x2, x29, #0x80
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldr	q0, [x1]
               	frecpe	v0.4s, v0.4s
               	sub	x3, x29, #0x70
               	stur	q0, [x29, #-0x70]
               	ldur	q1, [x29, #-0x80]
               	frecps	v1.4s, v1.4s, v0.4s
               	fmul	v0.4s, v0.4s, v1.4s
               	stur	q0, [x29, #-0x70]
               	ldur	q1, [x29, #-0x80]
               	frecps	v1.4s, v1.4s, v0.4s
               	fmul	v0.4s, v0.4s, v1.4s
               	stur	q0, [x29, #-0x70]
               	ldur	q1, [x29, #-0x80]
               	frsqrte	v0.4s, v1.4s
               	sub	x4, x29, #0x60
               	stur	q0, [x29, #-0x60]
               	fmul	v2.4s, v1.4s, v0.4s
               	frsqrts	v2.4s, v2.4s, v0.4s
               	fmul	v0.4s, v0.4s, v2.4s
               	stur	q0, [x29, #-0x60]
               	fmul	v1.4s, v1.4s, v0.4s
               	frsqrts	v1.4s, v1.4s, v0.4s
               	fmul	v0.4s, v0.4s, v1.4s
               	stur	q0, [x29, #-0x60]
               	adrp	x16, <addr>
               	ldr	s1, [x16, #0x80]
               	adrp	x16, <addr>
               	ldr	s2, [x16, #0x84]
               	adrp	x1, <page>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.ge	<addr>
               	ldr	s0, [x3, x0, lsl #2]
               	ldr	s3, [x2, x0, lsl #2]
               	fmov	s4, #1.00000000
               	fnmsub	s0, s0, s3, s4
               	fabs	s0, s0
               	fcmpe	s0, s1
               	b.le	<addr>
               	ldrsw	x5, [x1, #0x20]
               	orr	x5, x5, #0x10
               	str	w5, [x1, #0x20]
               	ldr	s0, [x4, x0, lsl #2]
               	fmul	s0, s0, s0
               	sub	x5, x29, #0x80
               	ldr	s3, [x5, x0, lsl #2]
               	fmov	s4, #1.00000000
               	fnmsub	s0, s0, s3, s4
               	fabs	s0, s0
               	fcmpe	s0, s2
               	b.le	<addr>
               	ldrsw	x5, [x1, #0x20]
               	orr	x5, x5, #0x10
               	str	w5, [x1, #0x20]
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	ldp	x29, x30, [sp, #0xf0]
               	ldr	x28, [sp, #0x50]
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x100
               	ret
               	cmp	w1, #0x7ff
               	b.ne	<addr>
               	cmp	x0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	cmp	w1, #0xff
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
