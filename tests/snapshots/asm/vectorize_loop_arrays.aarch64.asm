
vectorize_loop_arrays.aarch64:	file format elf64-littleaarch64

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

<add_f32_restrict>:
               	sxtw	x3, w3
               	mov	x4, #0x0                // =0
               	cmp	x3, #0x8
               	b.lt	<addr>
               	and	x4, x3, #0xfffffffffffffffc
               	lsl	x6, x4, #2
               	mov	x5, #0x0                // =0
               	add	x7, x1, x5
               	ldr	q0, [x7]
               	add	x7, x2, x5
               	ldr	q1, [x7]
               	fadd	v0.4s, v0.4s, v1.4s
               	add	x7, x0, x5
               	str	q0, [x7]
               	add	x5, x5, #0x10
               	cmp	x5, x6
               	b.ne	<addr>
               	cmp	w4, w3
               	b.ge	<addr>
               	ldr	s0, [x1, x4, lsl #2]
               	ldr	s1, [x2, x4, lsl #2]
               	fadd	s0, s0, s1
               	str	s0, [x0, x4, lsl #2]
               	add	x4, x4, #0x1
               	cmp	w4, w3
               	b.lt	<addr>
               	ret

<scale_bias_f64_may_alias>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x4
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffffe
               	lsl	x5, x4, #3
               	add	x6, x0, x5
               	add	x7, x1, x5
               	cmp	x6, x1
               	cset	x6, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x6, x6, x7
               	cbz	x6, <addr>
               	mov	x3, #0x0                // =0
               	dup	v2.2d, v1.d[0]
               	add	x6, x1, x3
               	ldr	q3, [x6]
               	mov	v4.16b, v2.16b
               	fmla	v4.2d, v3.2d, v0.d[0]
               	add	x6, x0, x3
               	str	q4, [x6]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	d2, [x1, x3, lsl #3]
               	fmadd	d2, d2, d0, d1
               	str	d2, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<sdiv_pow2_i32>:
               	sxtw	x3, w3
               	mov	x4, #0x0                // =0
               	cmp	x3, #0x8
               	b.lt	<addr>
               	and	x4, x3, #0xfffffffffffffffc
               	lsl	x7, x4, #2
               	mov	x5, #0x0                // =0
               	movi	v2.4s, #0x7
               	add	x6, x2, x5
               	ldr	q0, [x6]
               	sshr	v1.4s, v0.4s, #0x1f
               	ushr	v1.4s, v1.4s, #0x1e
               	add	v0.4s, v0.4s, v1.4s
               	sshr	v0.4s, v0.4s, #0x2
               	add	x8, x0, x5
               	str	q0, [x8]
               	ldr	q0, [x6]
               	sshr	v1.4s, v0.4s, #0x1f
               	ushr	v1.4s, v1.4s, #0x1d
               	add	v0.4s, v0.4s, v1.4s
               	and	v0.16b, v0.16b, v2.16b
               	sub	v0.4s, v0.4s, v1.4s
               	add	x6, x1, x5
               	str	q0, [x6]
               	add	x5, x5, #0x10
               	cmp	x5, x7
               	b.ne	<addr>
               	cmp	w4, w3
               	b.ge	<addr>
               	ldrsw	x5, [x2, x4, lsl #2]
               	add	x5, x5, x5, lsr #62
               	asr	x5, x5, #2
               	str	w5, [x0, x4, lsl #2]
               	ldrsw	x5, [x2, x4, lsl #2]
               	lsr	x6, x5, #61
               	add	x5, x5, x6
               	and	x5, x5, #0x7
               	sub	x5, x5, x6
               	str	w5, [x1, x4, lsl #2]
               	add	x4, x4, #0x1
               	cmp	w4, w3
               	b.lt	<addr>
               	ret

<header_iv_extend>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x8
               	b.lt	<addr>
               	and	x3, x2, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v0.2d, x16
               	mov	x6, #0x2                // =2
               	movk	x6, #0x3, lsl #32
               	mov	v0.d[1], x6
               	movi	v1.4s, #0x4
               	add	x6, x1, x4
               	ldr	q2, [x6]
               	add	v2.4s, v2.4s, v0.4s
               	add	x6, x0, x4
               	str	q2, [x6]
               	add	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w2
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	add	x4, x4, x3
               	str	w4, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<zext_iv_high_bits>:
               	ldrsw	x2, [x1]
               	add	x2, x2, #0x3
               	str	w2, [x0]
               	ldrsw	x2, [x1, #0x4]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x4]
               	ldrsw	x2, [x1, #0x8]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x8]
               	ldrsw	x2, [x1, #0xc]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0xc]
               	ldrsw	x2, [x1, #0x10]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x10]
               	ldrsw	x2, [x1, #0x14]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x14]
               	ldrsw	x2, [x1, #0x18]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x18]
               	ldrsw	x2, [x1, #0x1c]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x1c]
               	ldrsw	x2, [x1, #0x20]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x20]
               	ldrsw	x2, [x1, #0x24]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x24]
               	ldrsw	x2, [x1, #0x28]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x28]
               	ldrsw	x2, [x1, #0x2c]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x2c]
               	ldrsw	x2, [x1, #0x30]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x30]
               	ldrsw	x2, [x1, #0x34]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x34]
               	ldrsw	x2, [x1, #0x38]
               	add	x2, x2, #0x3
               	str	w2, [x0, #0x38]
               	ldrsw	x1, [x1, #0x3c]
               	add	x1, x1, #0x3
               	str	w1, [x0, #0x3c]
               	ret

<i32_cast_cond_wrap>:
               	mov	x3, #0x7ffffff0         // =2147483632
               	mov	x2, x3
               	cmp	w2, w1
               	b.eq	<addr>
               	sub	x4, x2, x3
               	mov	x5, #0x7                // =7
               	str	w5, [x0, x4, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, w1
               	b.ne	<addr>
               	ret

<cmp32_long_bound>:
               	mov	x2, #0x0                // =0
               	cmp	w2, w1
               	b.ge	<addr>
               	mov	x3, #0x63               // =99
               	str	w3, [x0, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, w1
               	b.lt	<addr>
               	ret

<non_restrict_fn_proto_dim>:
               	mov	x2, #0x1                // =1
               	str	w2, [x0]
               	mov	x2, #0x2                // =2
               	str	w2, [x1]
               	ldrsw	x0, [x0]
               	ret

<restrict_canceled_term>:
               	orr	x3, x1, x2
               	orr	x2, x0, x2
               	sub	x2, x3, x2
               	add	x0, x0, x2
               	mov	x2, #0x1                // =1
               	str	w2, [x1]
               	mov	x2, #0x2                // =2
               	str	w2, [x0]
               	ldrsw	x0, [x1]
               	ret

<restrict_phi_based_on>:
               	mov	x3, #0x0                // =0
               	add	x4, x1, #0x8
               	cmp	x4, x0
               	b.ne	<addr>
               	mov	x3, #0x1                // =1
               	str	w3, [x2]
               	mov	x3, #0x2                // =2
               	mov	x2, #0x1                // =1
               	str	w2, [x1, x3, lsl #2]
               	mov	x2, #0x2                // =2
               	str	w2, [x0]
               	ldrsw	x0, [x1, x3, lsl #2]
               	ret

<global_overlap_i32>:
               	mov	x1, #0x0                // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x1, #0x2
               	ldrsw	x3, [x0, x1, lsl #2]
               	add	x3, x3, #0x1
               	str	w3, [x0, x2, lsl #2]
               	add	x4, x1, #0x1
               	add	x3, x1, #0x3
               	ldrsw	x4, [x0, x4, lsl #2]
               	add	x4, x4, #0x1
               	str	w4, [x0, x3, lsl #2]
               	add	x4, x1, #0x4
               	ldrsw	x2, [x0, x2, lsl #2]
               	add	x2, x2, #0x1
               	str	w2, [x0, x4, lsl #2]
               	add	x1, x1, #0x5
               	ldrsw	x2, [x0, x3, lsl #2]
               	add	x2, x2, #0x1
               	str	w2, [x0, x1, lsl #2]
               	mov	x1, x4
               	cmp	w1, #0x20
               	b.lt	<addr>
               	ret

<global_step4_i32>:
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, x0, #0x4
               	ldrsw	x3, [x1, x0, lsl #2]
               	add	x3, x3, #0x3
               	str	w3, [x1, x2, lsl #2]
               	add	x3, x0, #0x1
               	add	x4, x0, #0x5
               	ldrsw	x3, [x1, x3, lsl #2]
               	add	x3, x3, #0x3
               	str	w3, [x1, x4, lsl #2]
               	add	x3, x0, #0x2
               	add	x4, x0, #0x6
               	ldrsw	x3, [x1, x3, lsl #2]
               	add	x3, x3, #0x3
               	str	w3, [x1, x4, lsl #2]
               	add	x3, x0, #0x3
               	add	x0, x0, #0x7
               	ldrsw	x3, [x1, x3, lsl #2]
               	add	x3, x3, #0x3
               	str	w3, [x1, x0, lsl #2]
               	mov	x0, x2
               	cmp	w0, #0x20
               	b.lt	<addr>
               	ret

<scratch_flip_i32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0x40
               	sub	x3, x0, #0x1
               	cmp	w1, w0
               	b.ge	<addr>
               	sub	x4, x3, x1
               	str	w4, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, w0
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0x80
               	sub	x3, x29, #0x40
               	cmp	w1, w0
               	b.ge	<addr>
               	ldrsw	x4, [x3, x1, lsl #2]
               	str	w4, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, w0
               	b.lt	<addr>
               	sub	x1, x29, #0x80
               	ldursw	x2, [x29, #-0x80]
               	sub	x0, x0, #0x1
               	ldrsw	x0, [x1, w0, sxtw #2]
               	stur	w0, [x29, #-0x40]
               	add	x0, x2, x0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x8c0
               	stp	d8, d9, [sp]
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	str	x24, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	fmov	s0, #1.50000000
               	fmov	s1, #-2.25000000
               	sub	x1, x29, #0x490
               	scvtf	s2, x0
               	fmul	s2, s2, s0
               	str	s2, [x1, x0, lsl #2]
               	sub	x2, x29, #0x3f0
               	and	x3, x0, #0x3
               	scvtf	s2, x3
               	fadd	s2, s1, s2
               	str	s2, [x2, x0, lsl #2]
               	add	x3, x0, #0x1
               	scvtf	s2, x3
               	fmul	s2, s2, s0
               	str	s2, [x1, x3, lsl #2]
               	and	x4, x3, #0x3
               	scvtf	s2, x4
               	fadd	s2, s1, s2
               	str	s2, [x2, x3, lsl #2]
               	add	x3, x0, #0x2
               	scvtf	s2, x3
               	fmul	s2, s2, s0
               	str	s2, [x1, x3, lsl #2]
               	and	x4, x3, #0x3
               	scvtf	s2, x4
               	fadd	s2, s1, s2
               	str	s2, [x2, x3, lsl #2]
               	add	x3, x0, #0x3
               	scvtf	s2, x3
               	fmul	s2, s2, s0
               	str	s2, [x1, x3, lsl #2]
               	and	x4, x3, #0x3
               	scvtf	s2, x4
               	fadd	s2, s1, s2
               	str	s2, [x2, x3, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	sub	x0, x29, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldr	w16, [x1, #0x18]
               	str	w16, [x0, #0x18]
               	mov	x24, #0x0               // =0
               	sub	x20, x29, #0x530
               	sub	x0, x29, #0x50
               	ldrsw	x21, [x0, x24, lsl #2]
               	mov	x0, #0x0                // =0
               	mov	x1, #0xc2c60000         // =3267756032
               	fmov	d16, x1
               	str	s16, [x20, x0, lsl #2]
               	add	x2, x0, #0x1
               	fmov	d16, x1
               	str	s16, [x20, x2, lsl #2]
               	add	x2, x0, #0x2
               	fmov	d16, x1
               	str	s16, [x20, x2, lsl #2]
               	add	x2, x0, #0x3
               	fmov	d16, x1
               	str	s16, [x20, x2, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	sub	x22, x29, #0x490
               	sub	x23, x29, #0x3f0
               	mov	x0, x20
               	mov	x3, x21
               	mov	x2, x23
               	mov	x1, x22
               	bl	<addr>
               	stur	wzr, [x29, #-0x30]
               	b	<addr>
               	ldursw	x0, [x29, #-0x30]
               	cmp	w0, w21
               	b.ge	<addr>
               	ldursw	x0, [x29, #-0x30]
               	ldr	s0, [x22, x0, lsl #2]
               	ldursw	x0, [x29, #-0x30]
               	ldr	s1, [x23, x0, lsl #2]
               	fadd	s0, s0, s1
               	ldursw	x0, [x29, #-0x30]
               	ldr	s1, [x20, x0, lsl #2]
               	fcmp	s1, s0
               	b.eq	<addr>
               	b	<addr>
               	mov	x17, #0xc2c60000        // =3267756032
               	fmov	s0, w17
               	b	<addr>
               	ldursw	x0, [x29, #-0x30]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x30]
               	ldursw	x0, [x29, #-0x30]
               	cmp	w0, #0x28
               	b.lt	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x7
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	sub	x1, x29, #0x2b0
               	add	x3, x0, #0x1
               	scvtf	d0, x3
               	str	d0, [x1, x0, lsl #3]
               	sub	x2, x29, #0x170
               	str	d0, [x2, x0, lsl #3]
               	add	x4, x0, #0x2
               	scvtf	d0, x4
               	str	d0, [x1, x3, lsl #3]
               	str	d0, [x2, x3, lsl #3]
               	add	x3, x0, #0x3
               	scvtf	d0, x3
               	str	d0, [x1, x4, lsl #3]
               	str	d0, [x2, x4, lsl #3]
               	add	x0, x0, #0x4
               	scvtf	d0, x0
               	str	d0, [x1, x3, lsl #3]
               	str	d0, [x2, x3, lsl #3]
               	cmp	w0, #0x28
               	b.lt	<addr>
               	sub	x20, x29, #0x2b0
               	add	x0, x20, #0x8
               	fmov	d8, #0.50000000
               	fmov	d9, #1.00000000
               	fmov	d0, d8
               	fmov	d1, d9
               	mov	x1, x20
               	mov	x2, #0x23               // =35
               	bl	<addr>
               	stur	wzr, [x29, #-0x28]
               	b	<addr>
               	sub	x0, x29, #0x170
               	ldursw	x1, [x29, #-0x28]
               	add	x1, x1, #0x1
               	ldursw	x2, [x29, #-0x28]
               	ldr	d0, [x0, x2, lsl #3]
               	fmadd	d0, d0, d8, d9
               	str	d0, [x0, w1, sxtw #3]
               	ldursw	x0, [x29, #-0x28]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x28]
               	ldursw	x0, [x29, #-0x28]
               	cmp	w0, #0x23
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	d0, [x20, x0, lsl #3]
               	sub	x1, x29, #0x170
               	ldr	d1, [x1, x0, lsl #3]
               	fcmp	d0, d1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.lt	<addr>
               	sub	x1, x29, #0x6e0
               	mov	x0, #-0x7fffffff80000001 // =-9223372034707292161
               	str	x0, [sp, #0x1e0]
               	mov	x0, #0x8                // =8
               	mov	x2, #0x3                // =3
               	movk	x2, #0x4000, lsl #16
               	movk	x2, #0xfffd, lsl #32
               	movk	x2, #0xbfff, lsl #48
               	str	x2, [sp, #0x1e8]
               	mov	x2, #0xffffffff         // =4294967295
               	str	x2, [sp, #0x1f0]
               	mov	x2, #0x1                // =1
               	movk	x2, #0xfff9, lsl #32
               	movk	x2, #0xffff, lsl #48
               	str	x2, [sp, #0x1f8]
               	mov	x2, #0xe103             // =57603
               	movk	x2, #0x5f5, lsl #16
               	sub	x3, x0, #0x14
               	mul	x3, x3, x2
               	str	w3, [x1, x0, lsl #2]
               	add	x3, x0, #0x1
               	sub	x4, x3, #0x14
               	mul	x4, x4, x2
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x0, #0x2
               	sub	x4, x3, #0x14
               	mul	x4, x4, x2
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x0, #0x3
               	sub	x4, x3, #0x14
               	mul	x4, x4, x2
               	str	w4, [x1, x3, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x24
               	b.lt	<addr>
               	sub	x20, x29, #0x650
               	sub	x21, x29, #0x5c0
               	sub	x22, x29, #0x6e0
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x21
               	mov	x3, #0x24               // =36
               	bl	<addr>
               	stur	wzr, [x29, #-0x20]
               	b	<addr>
               	ldursw	x0, [x29, #-0x20]
               	ldrsw	x0, [x22, x0, lsl #2]
               	ldursw	x1, [x29, #-0x20]
               	ldrsw	x1, [x20, x1, lsl #2]
               	add	x2, x0, x0, lsr #62
               	asr	x2, x2, #2
               	cmp	w1, w2
               	b.ne	<addr>
               	ldursw	x1, [x29, #-0x20]
               	ldrsw	x2, [x21, x1, lsl #2]
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmp	w2, w0
               	b.ne	<addr>
               	ldursw	x0, [x29, #-0x20]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x20]
               	ldursw	x0, [x29, #-0x20]
               	cmp	w0, #0x24
               	b.lt	<addr>
               	mov	x2, #0x0                // =0
               	mov	x0, #0x19               // =25
               	mov	x4, #0xa                // =10
               	cmp	x0, #0x8
               	b.lt	<addr>
               	and	x0, x0, #0xfffffffffffffffc
               	lsl	x3, x0, #2
               	sub	x5, x29, #0x748
               	sub	x6, x29, #0x7b0
               	mov	x1, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v0.2d, x16
               	mov	x7, #0x2                // =2
               	movk	x7, #0x3, lsl #32
               	mov	v0.d[1], x7
               	movi	v1.4s, #0x4
               	movi	v2.4s, #0xa
               	movi	v3.2d, #0000000000000000
               	mul	v4.4s, v0.4s, v2.4s
               	add	x7, x5, x1
               	str	q4, [x7]
               	add	x7, x6, x1
               	str	q3, [x7]
               	add	v0.4s, v0.4s, v1.4s
               	add	x1, x1, #0x10
               	cmp	x1, x3
               	b.ne	<addr>
               	cmp	w0, #0x19
               	b.ge	<addr>
               	sub	x1, x29, #0x748
               	mul	x3, x0, x4
               	str	w3, [x1, x0, lsl #2]
               	sub	x1, x29, #0x7b0
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x19
               	b.lt	<addr>
               	sub	x20, x29, #0x7b0
               	sub	x21, x29, #0x748
               	mov	x0, x20
               	mov	x1, x21
               	mov	x2, #0x15               // =21
               	bl	<addr>
               	stur	wzr, [x29, #-0x18]
               	b	<addr>
               	ldursw	x0, [x29, #-0x18]
               	ldrsw	x0, [x20, x0, lsl #2]
               	ldursw	x1, [x29, #-0x18]
               	ldrsw	x1, [x21, x1, lsl #2]
               	ldursw	x2, [x29, #-0x18]
               	add	x1, x1, x2
               	cmp	w0, w1
               	b.ne	<addr>
               	ldursw	x0, [x29, #-0x18]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x18]
               	ldursw	x0, [x29, #-0x18]
               	cmp	w0, #0x15
               	b.lt	<addr>
               	mov	x0, #0x200000000        // =8589934592
               	str	x0, [sp, #0xd0]
               	str	xzr, [sp, #0x90]
               	mov	x0, #0x4                // =4
               	movk	x0, #0x6, lsl #32
               	str	x0, [sp, #0xd8]
               	str	xzr, [sp, #0x98]
               	mov	x0, #0x8                // =8
               	movk	x0, #0xa, lsl #32
               	str	x0, [sp, #0xe0]
               	str	xzr, [sp, #0xa0]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xe, lsl #32
               	str	x0, [sp, #0xe8]
               	str	xzr, [sp, #0xa8]
               	mov	x0, #0x10               // =16
               	movk	x0, #0x12, lsl #32
               	str	x0, [sp, #0xf0]
               	str	xzr, [sp, #0xb0]
               	mov	x0, #0x14               // =20
               	movk	x0, #0x16, lsl #32
               	str	x0, [sp, #0xf8]
               	str	xzr, [sp, #0xb8]
               	mov	x0, #0x18               // =24
               	movk	x0, #0x1a, lsl #32
               	str	x0, [sp, #0x100]
               	str	xzr, [sp, #0xc0]
               	mov	x0, #0x1c               // =28
               	movk	x0, #0x1e, lsl #32
               	sub	x20, x29, #0x830
               	sub	x21, x29, #0x7f0
               	str	x0, [sp, #0x108]
               	str	xzr, [sp, #0xc8]
               	mov	x0, x20
               	mov	x1, x21
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldrsw	x1, [x20, x0, lsl #2]
               	ldrsw	x2, [x21, x0, lsl #2]
               	add	x2, x2, #0x3
               	cmp	w1, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	sub	x20, x29, #0x350
               	str	xzr, [sp, #0x570]
               	str	xzr, [sp, #0x578]
               	str	xzr, [sp, #0x580]
               	str	xzr, [sp, #0x588]
               	str	xzr, [sp, #0x590]
               	str	xzr, [sp, #0x598]
               	str	xzr, [sp, #0x5a0]
               	str	xzr, [sp, #0x5a8]
               	str	xzr, [sp, #0x5b0]
               	str	xzr, [sp, #0x5b8]
               	str	xzr, [sp, #0x5c0]
               	str	xzr, [sp, #0x5c8]
               	str	xzr, [sp, #0x5d0]
               	str	xzr, [sp, #0x5d8]
               	str	xzr, [sp, #0x5e0]
               	str	xzr, [sp, #0x5e8]
               	str	xzr, [sp, #0x5f0]
               	str	xzr, [sp, #0x5f8]
               	str	xzr, [sp, #0x600]
               	str	xzr, [sp, #0x608]
               	mov	x0, x20
               	mov	x1, #-0xfff0            // =-65520
               	movk	x1, #0x8000, lsl #16
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	cmp	w0, #0x20
               	mov	x16, #0x7               // =7
               	csel	x2, x16, x1, lt
               	ldrsw	x3, [x20, x0, lsl #2]
               	cmp	w3, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.lt	<addr>
               	sub	x0, x29, #0x850
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	mov	x1, #0x100000000        // =4294967296
               	bl	<addr>
               	ldrsw	x0, [sp, #0x70]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x8c]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x46               // =70
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [sp, #0x40]
               	sub	x0, x29, #0x880
               	sub	x1, x29, #0x880
               	bl	<addr>
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x50               // =80
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #0x0                // =0
               	str	w2, [sp, #0x48]
               	str	w2, [sp, #0x50]
               	sub	x0, x29, #0x878
               	sub	x1, x29, #0x870
               	bl	<addr>
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x51               // =81
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x1, x29, #0x860
               	stp	xzr, xzr, [x1]
               	str	wzr, [sp, #0x58]
               	add	x0, x1, #0x8
               	sub	x2, x29, #0x868
               	bl	<addr>
               	cmp	w0, #0x2
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x58]
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x52               // =82
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x3, x0, x0, lsl #2
               	str	w3, [x1, x0, lsl #2]
               	sub	x2, x29, #0xf0
               	str	w3, [x2, x0, lsl #2]
               	add	x3, x0, #0x1
               	add	x4, x3, x3, lsl #2
               	str	w4, [x1, x3, lsl #2]
               	str	w4, [x2, x3, lsl #2]
               	add	x3, x0, #0x2
               	add	x4, x3, x3, lsl #2
               	str	w4, [x1, x3, lsl #2]
               	str	w4, [x2, x3, lsl #2]
               	add	x3, x0, #0x3
               	add	x4, x3, x3, lsl #2
               	str	w4, [x1, x3, lsl #2]
               	str	w4, [x2, x3, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x30
               	b.lt	<addr>
               	bl	<addr>
               	stur	wzr, [x29, #-0x10]
               	b	<addr>
               	sub	x0, x29, #0xf0
               	ldursw	x1, [x29, #-0x10]
               	add	x1, x1, #0x2
               	ldursw	x2, [x29, #-0x10]
               	ldrsw	x2, [x0, x2, lsl #2]
               	add	x2, x2, #0x1
               	str	w2, [x0, w1, sxtw #2]
               	ldursw	x0, [x29, #-0x10]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x10]
               	ldursw	x0, [x29, #-0x10]
               	cmp	w0, #0x20
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsw	x2, [x1, x0, lsl #2]
               	sub	x3, x29, #0xf0
               	ldrsw	x3, [x3, x0, lsl #2]
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lt	<addr>
               	bl	<addr>
               	stur	wzr, [x29, #-0x8]
               	b	<addr>
               	sub	x0, x29, #0xf0
               	ldursw	x1, [x29, #-0x8]
               	add	x1, x1, #0x4
               	ldursw	x2, [x29, #-0x8]
               	ldrsw	x2, [x0, x2, lsl #2]
               	add	x2, x2, #0x3
               	str	w2, [x0, w1, sxtw #2]
               	ldursw	x0, [x29, #-0x8]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x8]
               	ldursw	x0, [x29, #-0x8]
               	cmp	w0, #0x20
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsw	x2, [x1, x0, lsl #2]
               	sub	x3, x29, #0xf0
               	ldrsw	x3, [x3, x0, lsl #2]
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5b               // =91
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5a               // =90
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3c               // =60
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x32               // =50
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x28               // =40
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x2
               	b	<addr>
               	mov	x0, #0x1e               // =30
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x14               // =20
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8c0
               	ldp	x29, x30, [sp], #0x10
               	ret
