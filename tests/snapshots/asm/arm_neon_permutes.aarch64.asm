
arm_neon_permutes.aarch64:	file format elf64-littleaarch64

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

<check_u16q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	add	x2, sp, #0x60
               	mov	x0, #0x181              // =385
               	strh	w0, [sp, #0x60]
               	add	x3, sp, #0x70
               	mov	x0, #0x3c2              // =962
               	strh	w0, [sp, #0x70]
               	mov	x0, #0x17e              // =382
               	strh	w0, [sp, #0x62]
               	mov	x0, #0x142              // =322
               	strh	w0, [sp, #0x72]
               	mov	x0, #0x2fe              // =766
               	strh	w0, [sp, #0x64]
               	mov	x0, #0x4f3              // =1267
               	strh	w0, [sp, #0x74]
               	mov	x0, #0x4                // =4
               	strh	w0, [sp, #0x66]
               	mov	x0, #0xc                // =12
               	strh	w0, [sp, #0x76]
               	mov	x0, #0x1                // =1
               	strh	w0, [sp, #0x68]
               	mov	x0, #0x278              // =632
               	strh	w0, [sp, #0x78]
               	mov	x0, #0x100              // =256
               	strh	w0, [sp, #0x6a]
               	mov	x0, #0x287              // =647
               	strh	w0, [sp, #0x7a]
               	mov	x0, #0x1ff              // =511
               	strh	w0, [sp, #0x6c]
               	mov	x0, #0x4f8              // =1272
               	strh	w0, [sp, #0x7c]
               	mov	x0, #0x37               // =55
               	strh	w0, [sp, #0x6e]
               	mov	x0, #0x106              // =262
               	strh	w0, [sp, #0x7e]
               	ldp	q0, q1, [sp, #0x60]
               	zip1	v2.8h, v0.8h, v1.8h
               	mov	x9, sp
               	str	q2, [sp]
               	zip2	v2.8h, v0.8h, v1.8h
               	str	q2, [sp, #0x10]
               	uzp1	v2.8h, v0.8h, v1.8h
               	str	q2, [sp, #0x20]
               	uzp2	v2.8h, v0.8h, v1.8h
               	str	q2, [sp, #0x30]
               	trn1	v2.8h, v0.8h, v1.8h
               	str	q2, [sp, #0x40]
               	trn2	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x50]
               	mov	x0, #0x0                // =0
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldrh	w4, [x3, x5, lsl #1]
               	add	x5, x5, #0x4
               	ldrh	w5, [x3, x5, lsl #1]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	ldrh	w6, [x2, x1, lsl #1]
               	add	x8, x1, #0x1
               	cmp	w8, #0x8
               	b.ge	<addr>
               	ldrh	w1, [x2, x8, lsl #1]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldrh	w7, [x3, x7, lsl #1]
               	ldrh	w8, [x3, x0, lsl #1]
               	ldrh	w15, [x9, x0, lsl #1]
               	cmp	w15, w4
               	b.ne	<addr>
               	ldrh	w4, [x10, x0, lsl #1]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrh	w4, [x11, x0, lsl #1]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldrh	w4, [x12, x0, lsl #1]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrh	w1, [x13, x0, lsl #1]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldrh	w1, [x14, x0, lsl #1]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldrh	w7, [x2, x0, lsl #1]
               	add	x8, x0, #0x1
               	ldrh	w8, [x2, x8, lsl #1]
               	b	<addr>
               	sub	x1, x1, #0x7
               	ldrh	w1, [x3, x1, lsl #1]
               	b	<addr>
               	sub	x6, x1, #0x8
               	ldrh	w6, [x3, x6, lsl #1]
               	b	<addr>
               	ldrh	w4, [x2, x5, lsl #1]
               	add	x5, x5, #0x4
               	ldrh	w5, [x2, x5, lsl #1]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s32>:
               	stp	x20, x21, [sp, #-0x70]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	add	x8, sp, #0x20
               	mov	x0, #0x181              // =385
               	movk	x0, #0x17e, lsl #32
               	add	x9, sp, #0x28
               	mov	x1, #0x3c2              // =962
               	movk	x1, #0x142, lsl #32
               	str	x0, [sp, #0x20]
               	str	x1, [sp, #0x28]
               	ldp	d0, d1, [sp, #0x20]
               	zip1	v2.2s, v0.2s, v1.2s
               	add	x7, sp, #0x30
               	str	d2, [sp, #0x30]
               	zip2	v2.2s, v0.2s, v1.2s
               	str	d2, [sp, #0x38]
               	uzp1	v2.2s, v0.2s, v1.2s
               	str	d2, [sp, #0x40]
               	uzp2	v2.2s, v0.2s, v1.2s
               	str	d2, [sp, #0x48]
               	trn1	v2.2s, v0.2s, v1.2s
               	str	d2, [sp, #0x50]
               	trn2	v0.2s, v0.2s, v1.2s
               	str	d0, [sp, #0x58]
               	mov	x0, #0x0                // =0
               	ldpsw	x3, x10, [sp, #0x28]
               	ldpsw	x11, x4, [sp, #0x20]
               	add	x12, x7, #0x8
               	add	x13, x7, #0x10
               	add	x14, x7, #0x18
               	add	x15, x7, #0x20
               	add	x20, x7, #0x28
               	lsl	x1, x0, #1
               	cbz	x0, <addr>
               	mov	x21, x3
               	mov	x22, x10
               	cmp	w1, #0x2
               	b.ge	<addr>
               	ldrsw	x5, [x8, x1, lsl #2]
               	add	x2, x1, #0x1
               	cmp	w2, #0x2
               	b.ge	<addr>
               	mov	x6, x4
               	cbz	x0, <addr>
               	sub	x1, x0, #0x1
               	ldrsw	x1, [x9, x1, lsl #2]
               	ldrsw	x2, [x9, x0, lsl #2]
               	ldrsw	x23, [x7, x0, lsl #2]
               	cmp	w23, w21
               	b.ne	<addr>
               	ldrsw	x21, [x12, x0, lsl #2]
               	cmp	w21, w22
               	b.ne	<addr>
               	ldrsw	x21, [x13, x0, lsl #2]
               	cmp	w21, w5
               	b.ne	<addr>
               	ldrsw	x5, [x14, x0, lsl #2]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsw	x5, [x15, x0, lsl #2]
               	cmp	w5, w1
               	b.ne	<addr>
               	ldrsw	x1, [x20, x0, lsl #2]
               	cmp	w1, w2
               	b.eq	<addr>
               	b	<addr>
               	ldrsw	x1, [x8, x0, lsl #2]
               	add	x2, x0, #0x1
               	ldrsw	x2, [x8, x2, lsl #2]
               	b	<addr>
               	sub	x1, x1, #0x1
               	ldrsw	x6, [x9, x1, lsl #2]
               	b	<addr>
               	mov	x5, x3
               	b	<addr>
               	mov	x21, x11
               	mov	x22, x4
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x60]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x70
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x60]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x70
               	ret

<check_u32q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	add	x2, sp, #0x60
               	mov	x0, #0x181              // =385
               	str	w0, [sp, #0x60]
               	add	x3, sp, #0x70
               	mov	x0, #0x3c2              // =962
               	str	w0, [sp, #0x70]
               	mov	x0, #0x17e              // =382
               	str	w0, [sp, #0x64]
               	mov	x0, #0x142              // =322
               	str	w0, [sp, #0x74]
               	mov	x0, #0x2fe              // =766
               	str	w0, [sp, #0x68]
               	mov	x0, #0x4f3              // =1267
               	str	w0, [sp, #0x78]
               	mov	x0, #0x4                // =4
               	str	w0, [sp, #0x6c]
               	mov	x0, #0xc                // =12
               	str	w0, [sp, #0x7c]
               	ldp	q0, q1, [sp, #0x60]
               	zip1	v2.4s, v0.4s, v1.4s
               	mov	x9, sp
               	str	q2, [sp]
               	zip2	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x10]
               	uzp1	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x20]
               	uzp2	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x30]
               	trn1	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x40]
               	trn2	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x50]
               	mov	x0, #0x0                // =0
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldr	w4, [x3, x5, lsl #2]
               	add	x5, x5, #0x2
               	ldr	w5, [x3, x5, lsl #2]
               	cmp	w1, #0x4
               	b.ge	<addr>
               	ldr	w6, [x2, x1, lsl #2]
               	add	x8, x1, #0x1
               	cmp	w8, #0x4
               	b.ge	<addr>
               	ldr	w1, [x2, x8, lsl #2]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldr	w7, [x3, x7, lsl #2]
               	ldr	w8, [x3, x0, lsl #2]
               	ldr	w15, [x9, x0, lsl #2]
               	cmp	w15, w4
               	b.ne	<addr>
               	ldr	w4, [x10, x0, lsl #2]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldr	w4, [x11, x0, lsl #2]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldr	w4, [x12, x0, lsl #2]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldr	w1, [x13, x0, lsl #2]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldr	w1, [x14, x0, lsl #2]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldr	w7, [x2, x0, lsl #2]
               	add	x8, x0, #0x1
               	ldr	w8, [x2, x8, lsl #2]
               	b	<addr>
               	sub	x1, x1, #0x3
               	ldr	w1, [x3, x1, lsl #2]
               	b	<addr>
               	sub	x6, x1, #0x4
               	ldr	w6, [x3, x6, lsl #2]
               	b	<addr>
               	ldr	w4, [x2, x5, lsl #2]
               	add	x5, x5, #0x2
               	ldr	w5, [x2, x5, lsl #2]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x48]
               	str	s0, [sp]
               	add	x4, sp, #0x8
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x4c]
               	str	s0, [sp, #0x8]
               	mov	x16, #0x43bf0000        // =1136590848
               	fmov	s0, w16
               	str	s0, [sp, #0x4]
               	mov	x16, #0x43a10000        // =1134624768
               	fmov	s0, w16
               	str	s0, [sp, #0xc]
               	ldp	d0, d1, [sp]
               	zip1	v2.2s, v0.2s, v1.2s
               	add	x2, sp, #0x10
               	str	d2, [sp, #0x10]
               	zip2	v2.2s, v0.2s, v1.2s
               	str	d2, [sp, #0x18]
               	uzp1	v2.2s, v0.2s, v1.2s
               	str	d2, [sp, #0x20]
               	uzp2	v2.2s, v0.2s, v1.2s
               	str	d2, [sp, #0x28]
               	trn1	v2.2s, v0.2s, v1.2s
               	str	d2, [sp, #0x30]
               	trn2	v0.2s, v0.2s, v1.2s
               	str	d0, [sp, #0x38]
               	mov	x0, #0x0                // =0
               	ldp	s2, s6, [sp, #0x8]
               	ldp	s7, s3, [sp]
               	add	x5, x2, #0x8
               	add	x6, x2, #0x10
               	add	x7, x2, #0x18
               	add	x8, x2, #0x20
               	add	x9, x2, #0x28
               	lsl	x1, x0, #1
               	cbz	x0, <addr>
               	fmov	d19, d2
               	fmov	d20, d6
               	cmp	w1, #0x2
               	b.ge	<addr>
               	ldr	s4, [x3, x1, lsl #2]
               	add	x10, x1, #0x1
               	cmp	w10, #0x2
               	b.ge	<addr>
               	fmov	d5, d3
               	cbz	x0, <addr>
               	sub	x1, x0, #0x1
               	ldr	s0, [x4, x1, lsl #2]
               	ldr	s1, [x4, x0, lsl #2]
               	ldr	s21, [x2, x0, lsl #2]
               	fcmp	s21, s19
               	b.ne	<addr>
               	ldr	s19, [x5, x0, lsl #2]
               	fcmp	s19, s20
               	b.ne	<addr>
               	ldr	s19, [x6, x0, lsl #2]
               	fcmp	s19, s4
               	b.ne	<addr>
               	ldr	s4, [x7, x0, lsl #2]
               	fcmp	s4, s5
               	b.ne	<addr>
               	ldr	s4, [x8, x0, lsl #2]
               	fcmp	s4, s0
               	b.ne	<addr>
               	ldr	s0, [x9, x0, lsl #2]
               	fcmp	s0, s1
               	b.eq	<addr>
               	b	<addr>
               	ldr	s0, [x3, x0, lsl #2]
               	add	x1, x0, #0x1
               	ldr	s1, [x3, x1, lsl #2]
               	b	<addr>
               	sub	x1, x1, #0x1
               	ldr	s5, [x4, x1, lsl #2]
               	b	<addr>
               	fmov	d4, d2
               	b	<addr>
               	fmov	d19, d7
               	fmov	d20, d3
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f32q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	add	x2, sp, #0x60
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x48]
               	str	s0, [sp, #0x60]
               	add	x3, sp, #0x70
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x4c]
               	str	s0, [sp, #0x70]
               	mov	x16, #0x43bf0000        // =1136590848
               	fmov	s0, w16
               	str	s0, [sp, #0x64]
               	mov	x16, #0x43a10000        // =1134624768
               	fmov	s0, w16
               	str	s0, [sp, #0x74]
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x50]
               	str	s0, [sp, #0x68]
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x54]
               	str	s0, [sp, #0x78]
               	fmov	s0, #4.00000000
               	str	s0, [sp, #0x6c]
               	fmov	s0, #12.00000000
               	str	s0, [sp, #0x7c]
               	ldp	q0, q1, [sp, #0x60]
               	zip1	v2.4s, v0.4s, v1.4s
               	mov	x6, sp
               	str	q2, [sp]
               	zip2	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x10]
               	uzp1	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x20]
               	uzp2	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x30]
               	trn1	v2.4s, v0.4s, v1.4s
               	str	q2, [sp, #0x40]
               	trn2	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x50]
               	mov	x0, #0x0                // =0
               	add	x7, x6, #0x10
               	add	x8, x6, #0x20
               	add	x9, x6, #0x30
               	add	x10, x6, #0x40
               	add	x11, x6, #0x50
               	lsr	x4, x0, #1
               	and	x5, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x5, <addr>
               	ldr	s0, [x3, x4, lsl #2]
               	add	x4, x4, #0x2
               	ldr	s1, [x3, x4, lsl #2]
               	cmp	w1, #0x4
               	b.ge	<addr>
               	ldr	s2, [x2, x1, lsl #2]
               	add	x4, x1, #0x1
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldr	s3, [x2, x4, lsl #2]
               	cbz	x5, <addr>
               	sub	x1, x0, #0x1
               	ldr	s4, [x3, x1, lsl #2]
               	ldr	s5, [x3, x0, lsl #2]
               	ldr	s6, [x6, x0, lsl #2]
               	fcmp	s6, s0
               	b.ne	<addr>
               	ldr	s0, [x7, x0, lsl #2]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	s0, [x8, x0, lsl #2]
               	fcmp	s0, s2
               	b.ne	<addr>
               	ldr	s0, [x9, x0, lsl #2]
               	fcmp	s0, s3
               	b.ne	<addr>
               	ldr	s0, [x10, x0, lsl #2]
               	fcmp	s0, s4
               	b.ne	<addr>
               	ldr	s0, [x11, x0, lsl #2]
               	fcmp	s0, s5
               	b.eq	<addr>
               	b	<addr>
               	ldr	s4, [x2, x0, lsl #2]
               	add	x1, x0, #0x1
               	ldr	s5, [x2, x1, lsl #2]
               	b	<addr>
               	sub	x1, x1, #0x3
               	ldr	s3, [x3, x1, lsl #2]
               	b	<addr>
               	sub	x4, x1, #0x4
               	ldr	s2, [x3, x4, lsl #2]
               	b	<addr>
               	ldr	s0, [x2, x4, lsl #2]
               	add	x4, x4, #0x2
               	ldr	s1, [x2, x4, lsl #2]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s64q>:
               	stp	x20, x21, [sp, #-0xb0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0xa0]
               	add	x29, sp, #0xa0
               	add	x8, sp, #0x80
               	mov	x0, #0x181              // =385
               	str	x0, [sp, #0x80]
               	add	x9, sp, #0x90
               	mov	x0, #0x3c2              // =962
               	str	x0, [sp, #0x90]
               	mov	x0, #0x17e              // =382
               	str	x0, [sp, #0x88]
               	mov	x0, #0x142              // =322
               	str	x0, [sp, #0x98]
               	ldp	q0, q1, [sp, #0x80]
               	zip1	v2.2d, v0.2d, v1.2d
               	add	x7, sp, #0x20
               	str	q2, [sp, #0x20]
               	zip2	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x30]
               	uzp1	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x40]
               	uzp2	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x50]
               	trn1	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x60]
               	trn2	v0.2d, v0.2d, v1.2d
               	str	q0, [sp, #0x70]
               	mov	x0, #0x0                // =0
               	ldp	x3, x10, [sp, #0x90]
               	ldp	x11, x4, [sp, #0x80]
               	add	x12, x7, #0x10
               	add	x13, x7, #0x20
               	add	x14, x7, #0x30
               	add	x15, x7, #0x40
               	add	x20, x7, #0x50
               	lsl	x1, x0, #1
               	cbz	x0, <addr>
               	mov	x21, x3
               	mov	x22, x10
               	cmp	w1, #0x2
               	b.ge	<addr>
               	ldr	x5, [x8, x1, lsl #3]
               	add	x2, x1, #0x1
               	cmp	w2, #0x2
               	b.ge	<addr>
               	mov	x6, x4
               	cbz	x0, <addr>
               	sub	x1, x0, #0x1
               	ldr	x1, [x9, x1, lsl #3]
               	ldr	x2, [x9, x0, lsl #3]
               	ldr	x23, [x7, x0, lsl #3]
               	cmp	x23, x21
               	b.ne	<addr>
               	ldr	x21, [x12, x0, lsl #3]
               	cmp	x21, x22
               	b.ne	<addr>
               	ldr	x21, [x13, x0, lsl #3]
               	cmp	x21, x5
               	b.ne	<addr>
               	ldr	x5, [x14, x0, lsl #3]
               	cmp	x5, x6
               	b.ne	<addr>
               	ldr	x5, [x15, x0, lsl #3]
               	cmp	x5, x1
               	b.ne	<addr>
               	ldr	x1, [x20, x0, lsl #3]
               	cmp	x1, x2
               	b.eq	<addr>
               	b	<addr>
               	ldr	x1, [x8, x0, lsl #3]
               	add	x2, x0, #0x1
               	ldr	x2, [x8, x2, lsl #3]
               	b	<addr>
               	sub	x1, x1, #0x1
               	ldr	x6, [x9, x1, lsl #3]
               	b	<addr>
               	mov	x5, x3
               	b	<addr>
               	mov	x21, x11
               	mov	x22, x4
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xa0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xb0
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0xa0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xb0
               	ret

<check_f64q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	add	x3, sp, #0x60
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x28]
               	str	d0, [sp, #0x60]
               	add	x4, sp, #0x70
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x30]
               	str	d0, [sp, #0x70]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x38]
               	str	d0, [sp, #0x68]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x40]
               	str	d0, [sp, #0x78]
               	ldp	q0, q1, [sp, #0x60]
               	zip1	v2.2d, v0.2d, v1.2d
               	mov	x2, sp
               	str	q2, [sp]
               	zip2	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x10]
               	uzp1	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x20]
               	uzp2	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x30]
               	trn1	v2.2d, v0.2d, v1.2d
               	str	q2, [sp, #0x40]
               	trn2	v0.2d, v0.2d, v1.2d
               	str	q0, [sp, #0x50]
               	mov	x0, #0x0                // =0
               	ldp	d2, d6, [sp, #0x70]
               	ldp	d7, d3, [sp, #0x60]
               	add	x5, x2, #0x10
               	add	x6, x2, #0x20
               	add	x7, x2, #0x30
               	add	x8, x2, #0x40
               	add	x9, x2, #0x50
               	lsl	x1, x0, #1
               	cbz	x0, <addr>
               	fmov	d19, d2
               	fmov	d20, d6
               	cmp	w1, #0x2
               	b.ge	<addr>
               	ldr	d4, [x3, x1, lsl #3]
               	add	x10, x1, #0x1
               	cmp	w10, #0x2
               	b.ge	<addr>
               	fmov	d5, d3
               	cbz	x0, <addr>
               	sub	x1, x0, #0x1
               	ldr	d0, [x4, x1, lsl #3]
               	ldr	d1, [x4, x0, lsl #3]
               	ldr	d21, [x2, x0, lsl #3]
               	fcmp	d21, d19
               	b.ne	<addr>
               	ldr	d19, [x5, x0, lsl #3]
               	fcmp	d19, d20
               	b.ne	<addr>
               	ldr	d19, [x6, x0, lsl #3]
               	fcmp	d19, d4
               	b.ne	<addr>
               	ldr	d4, [x7, x0, lsl #3]
               	fcmp	d4, d5
               	b.ne	<addr>
               	ldr	d4, [x8, x0, lsl #3]
               	fcmp	d4, d0
               	b.ne	<addr>
               	ldr	d0, [x9, x0, lsl #3]
               	fcmp	d0, d1
               	b.eq	<addr>
               	b	<addr>
               	ldr	d0, [x3, x0, lsl #3]
               	add	x1, x0, #0x1
               	ldr	d1, [x3, x1, lsl #3]
               	b	<addr>
               	sub	x1, x1, #0x1
               	ldr	d5, [x4, x1, lsl #3]
               	b	<addr>
               	fmov	d4, d2
               	b	<addr>
               	fmov	d19, d7
               	fmov	d20, d3
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_pairs>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x90
               	adrp	x0, <addr>
               	ldr	d0, [x0, #0x10]
               	adrp	x0, <addr>
               	ldr	d1, [x0, #0x18]
               	zip1	v2.4h, v0.4h, v1.4h
               	zip2	v3.4h, v0.4h, v1.4h
               	mov	x1, sp
               	stp	d2, d3, [sp]
               	uzp1	v2.4h, v0.4h, v1.4h
               	uzp2	v3.4h, v0.4h, v1.4h
               	add	x2, sp, #0x10
               	stp	d2, d3, [sp, #0x10]
               	trn1	v2.4h, v0.4h, v1.4h
               	trn2	v3.4h, v0.4h, v1.4h
               	add	x5, sp, #0x20
               	stp	d2, d3, [sp, #0x20]
               	zip1	v2.4h, v0.4h, v1.4h
               	add	x4, sp, #0x30
               	str	d2, [sp, #0x30]
               	zip2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x38]
               	uzp1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x40]
               	uzp2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x48]
               	trn1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x50]
               	trn2	v0.4h, v0.4h, v1.4h
               	str	d0, [sp, #0x58]
               	mov	x0, #0x0                // =0
               	add	x3, sp, #0x60
               	ldr	x16, [x1]
               	str	x16, [x3]
               	add	x1, x1, #0x8
               	add	x6, x3, #0x8
               	ldr	x16, [x1]
               	str	x16, [x6]
               	add	x1, x3, #0x10
               	ldr	x16, [x2]
               	str	x16, [x1]
               	add	x1, x2, #0x8
               	add	x2, x3, #0x18
               	ldr	x16, [x1]
               	str	x16, [x2]
               	add	x1, x3, #0x20
               	ldr	x16, [x5]
               	str	x16, [x1]
               	add	x1, x5, #0x8
               	add	x2, x3, #0x28
               	ldr	x16, [x1]
               	str	x16, [x2]
               	lsl	x2, x0, #3
               	add	x1, x3, x2
               	ldrsh	x5, [x1]
               	add	x2, x4, x2
               	ldrsh	x6, [x2]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsh	x5, [x1, #0x2]
               	ldrsh	x6, [x2, #0x2]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsh	x5, [x1, #0x4]
               	ldrsh	x6, [x2, #0x4]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsh	x1, [x1, #0x6]
               	ldrsh	x2, [x2, #0x6]
               	cmp	w1, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x6
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_dup>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x60
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	q1, [x0]
               	dup	v2.8b, v0.b[5]
               	add	x2, sp, #0x48
               	str	d2, [sp, #0x48]
               	dup	v2.8b, v1.b[13]
               	add	x3, sp, #0x50
               	str	d2, [sp, #0x50]
               	dup	v0.16b, v0.b[7]
               	mov	x4, sp
               	str	q0, [sp]
               	movi	v0.16b, #0xc0
               	add	x5, sp, #0x10
               	str	q0, [sp, #0x10]
               	dup	v0.4h, v1.h[6]
               	add	x6, sp, #0x58
               	str	d0, [sp, #0x58]
               	mov	x16, #0x12aa            // =4778
               	dup	v0.8h, w16
               	add	x8, sp, #0x20
               	str	q0, [sp, #0x20]
               	adrp	x0, <addr>
               	ldr	d0, [x0, #0x20]
               	dup	v0.4s, v0.s[1]
               	add	x10, sp, #0x30
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x9, #0x12aa             // =4778
               	mov	x7, #0xfd02             // =64770
               	fmov	s0, #-2.50000000
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	cmp	w0, #0x8
               	b.ge	<addr>
               	ldrsb	x1, [x2, x0]
               	cmp	w1, #0x55
               	b.ne	<addr>
               	ldrsb	x1, [x3, x0]
               	cmn	w1, #0x3
               	b.ne	<addr>
               	ldrsb	x1, [x4, x0]
               	cmp	w1, #0x12
               	b.ne	<addr>
               	ldrsb	x1, [x5, x0]
               	cmn	w1, #0x40
               	b.ne	<addr>
               	cmp	w0, #0x4
               	b.ge	<addr>
               	ldrh	w1, [x6, x0, lsl #1]
               	cmp	w1, w7
               	b.ne	<addr>
               	cmp	w0, #0x8
               	b.ge	<addr>
               	ldrh	w1, [x8, x0, lsl #1]
               	cmp	w1, w9
               	b.ne	<addr>
               	cmp	w0, #0x4
               	b.ge	<addr>
               	ldr	s1, [x10, x0, lsl #2]
               	fcmp	s1, s0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_tbl>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	add	x9, sp, #0x40
               	mov	x0, #0x7f80             // =32640
               	add	x2, sp, #0x50
               	mov	x1, #0x700              // =1792
               	add	x8, sp, #0x60
               	mov	x3, #0xc9c8             // =51656
               	strh	w0, [sp, #0x40]
               	strh	w1, [sp, #0x50]
               	strh	w3, [sp, #0x60]
               	mov	x0, #0x1ff              // =511
               	mov	x1, #0x150e             // =5390
               	mov	x3, #0xcbca             // =52170
               	strh	w0, [sp, #0x42]
               	strh	w1, [sp, #0x52]
               	strh	w3, [sp, #0x62]
               	mov	x0, #0x5500             // =21760
               	mov	x1, #0xc05              // =3077
               	mov	x3, #0xcdcc             // =52684
               	strh	w0, [sp, #0x44]
               	strh	w1, [sp, #0x54]
               	strh	w3, [sp, #0x64]
               	mov	x0, #0x12aa             // =4778
               	mov	x1, #0x313              // =787
               	mov	x3, #0xcfce             // =53198
               	strh	w0, [sp, #0x46]
               	strh	w1, [sp, #0x56]
               	strh	w3, [sp, #0x66]
               	mov	x0, #0xfe34             // =65076
               	mov	x1, #0x110a             // =4362
               	mov	x3, #0xd1d0             // =53712
               	strh	w0, [sp, #0x48]
               	strh	w1, [sp, #0x58]
               	strh	w3, [sp, #0x68]
               	mov	x0, #0x7e81             // =32385
               	mov	x1, #0x801              // =2049
               	mov	x3, #0xd3d2             // =54226
               	strh	w0, [sp, #0x4a]
               	strh	w1, [sp, #0x5a]
               	strh	w3, [sp, #0x6a]
               	mov	x0, #0xfd02             // =64770
               	mov	x1, #0x160f             // =5647
               	mov	x3, #0xd5d4             // =54740
               	strh	w0, [sp, #0x4c]
               	strh	w1, [sp, #0x5c]
               	strh	w3, [sp, #0x6c]
               	mov	x0, #0xc040             // =49216
               	mov	x1, #0xd06              // =3334
               	mov	x3, #0xd7d6             // =55254
               	strh	w0, [sp, #0x4e]
               	strh	w1, [sp, #0x5e]
               	strh	w3, [sp, #0x6e]
               	ldp	q0, q1, [sp, #0x40]
               	ldr	q3, [sp, #0x60]
               	fmov	d2, d1
               	fmov	d4, d3
               	tbl	v5.16b, { v0.16b }, v1.16b
               	mov	x5, sp
               	str	q5, [sp]
               	tbx	v3.16b, { v0.16b }, v1.16b
               	add	x6, sp, #0x10
               	str	q3, [sp, #0x10]
               	tbl	v1.8b, { v0.16b }, v2.8b
               	add	x10, sp, #0x28
               	str	d1, [sp, #0x28]
               	tbx	v4.8b, { v0.16b }, v2.8b
               	add	x11, sp, #0x30
               	str	d4, [sp, #0x30]
               	tbl	v0.8b, { v0.16b }, v2.8b
               	add	x12, sp, #0x38
               	str	d0, [sp, #0x38]
               	mov	x3, #0x0                // =0
               	mov	x0, x3
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	ldrb	w1, [x2, x0]
               	cmp	w1, #0x10
               	b.ge	<addr>
               	ldrb	w1, [x9, x1]
               	ldrb	w4, [x5, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrb	w7, [x6, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w4, #0x10
               	b.ge	<addr>
               	mov	x4, x1
               	cmp	w7, w4
               	b.ne	<addr>
               	cmp	w0, #0x8
               	b.ge	<addr>
               	ldrb	w4, [x10, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrb	w7, [x11, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w4, #0x10
               	b.ge	<addr>
               	mov	x4, x1
               	cmp	w7, w4
               	b.ne	<addr>
               	ldrsb	x4, [x12, x0]
               	sxtb	x1, w1
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	ldrb	w4, [x8, x0]
               	b	<addr>
               	ldrb	w4, [x8, x0]
               	b	<addr>
               	mov	x1, x3
               	b	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0xe0]!
               	stp	x29, x30, [sp, #0xd0]
               	add	x29, sp, #0xd0
               	add	x2, sp, #0x98
               	mov	x0, #0x7e81             // =32385
               	add	x3, sp, #0x88
               	mov	x1, #0x42c2             // =17090
               	strh	w0, [sp, #0x98]
               	strh	w1, [sp, #0x88]
               	mov	x0, #0x4fe              // =1278
               	mov	x1, #0xcf3              // =3315
               	strh	w0, [sp, #0x9a]
               	strh	w1, [sp, #0x8a]
               	mov	x1, #0x1                // =1
               	mov	x4, #0x8778             // =34680
               	mov	x0, #0x0                // =0
               	strh	w1, [sp, #0x9c]
               	strh	w4, [sp, #0x8c]
               	mov	x1, #0x37ff             // =14335
               	mov	x4, #0x6f8              // =1784
               	strh	w1, [sp, #0x9e]
               	strh	w4, [sp, #0x8e]
               	ldr	d0, [sp, #0x98]
               	ldr	d1, [sp, #0x88]
               	zip1	v2.8b, v0.8b, v1.8b
               	add	x9, sp, #0xa0
               	str	d2, [sp, #0xa0]
               	zip2	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0xa8]
               	uzp1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0xb0]
               	uzp2	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0xb8]
               	trn1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0xc0]
               	trn2	v0.8b, v0.8b, v1.8b
               	str	d0, [sp, #0xc8]
               	add	x10, x9, #0x8
               	add	x11, x9, #0x10
               	add	x12, x9, #0x18
               	add	x13, x9, #0x20
               	add	x14, x9, #0x28
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldrsb	x4, [x3, x5]
               	add	x5, x5, #0x4
               	ldrsb	x5, [x3, x5]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	ldrsb	x6, [x2, x1]
               	add	x8, x1, #0x1
               	cmp	w8, #0x8
               	b.ge	<addr>
               	ldrsb	x1, [x2, x8]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldrsb	x7, [x3, x7]
               	ldrsb	x8, [x3, x0]
               	ldrsb	x15, [x9, x0]
               	cmp	w15, w4
               	b.ne	<addr>
               	ldrsb	x4, [x10, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrsb	x4, [x11, x0]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldrsb	x4, [x12, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrsb	x1, [x13, x0]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldrsb	x1, [x14, x0]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldrsb	x7, [x2, x0]
               	add	x8, x0, #0x1
               	ldrsb	x8, [x2, x8]
               	b	<addr>
               	sub	x1, x1, #0x7
               	ldrsb	x1, [x3, x1]
               	b	<addr>
               	sub	x6, x1, #0x8
               	ldrsb	x6, [x3, x6]
               	b	<addr>
               	ldrsb	x4, [x2, x5]
               	add	x5, x5, #0x4
               	ldrsb	x5, [x2, x5]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x20, #0x0               // =0
               	add	x2, sp, #0x90
               	mov	x0, #0x7e81             // =32385
               	add	x3, sp, #0xc0
               	mov	x1, #0x42c2             // =17090
               	strh	w0, [sp, #0x90]
               	strh	w1, [sp, #0xc0]
               	mov	x0, #0x4fe              // =1278
               	mov	x1, #0xcf3              // =3315
               	strh	w0, [sp, #0x92]
               	strh	w1, [sp, #0xc2]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x8778             // =34680
               	strh	w0, [sp, #0x94]
               	strh	w1, [sp, #0xc4]
               	mov	x0, #0x37ff             // =14335
               	mov	x1, #0x6f8              // =1784
               	strh	w0, [sp, #0x96]
               	strh	w1, [sp, #0xc6]
               	mov	x0, #0xfb9d             // =64413
               	mov	x1, #0x545c             // =21596
               	strh	w0, [sp, #0x98]
               	strh	w1, [sp, #0xc8]
               	mov	x0, #0x7b84             // =31620
               	mov	x1, #0x2ab              // =683
               	strh	w0, [sp, #0x9a]
               	strh	w1, [sp, #0xca]
               	mov	x0, #0xf807             // =63495
               	mov	x1, #0xfd07             // =64775
               	strh	w0, [sp, #0x9c]
               	strh	w1, [sp, #0xcc]
               	mov	x0, #0x41c1             // =16833
               	mov	x1, #0x827d             // =33405
               	strh	w0, [sp, #0x9e]
               	strh	w1, [sp, #0xce]
               	ldr	q0, [sp, #0x90]
               	ldr	q1, [sp, #0xc0]
               	zip1	v2.16b, v0.16b, v1.16b
               	add	x9, sp, #0x10
               	str	q2, [sp, #0x10]
               	zip2	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x20]
               	uzp1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x30]
               	uzp2	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x40]
               	trn1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x50]
               	trn2	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x60]
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	mov	x0, #0x0                // =0
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldrsb	x4, [x3, x5]
               	add	x5, x5, #0x8
               	ldrsb	x5, [x3, x5]
               	cmp	w1, #0x10
               	b.ge	<addr>
               	ldrsb	x6, [x2, x1]
               	add	x8, x1, #0x1
               	cmp	w8, #0x10
               	b.ge	<addr>
               	ldrsb	x1, [x2, x8]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldrsb	x7, [x3, x7]
               	ldrsb	x8, [x3, x0]
               	ldrsb	x15, [x9, x0]
               	cmp	w15, w4
               	b.ne	<addr>
               	ldrsb	x4, [x10, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrsb	x4, [x11, x0]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldrsb	x4, [x12, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrsb	x1, [x13, x0]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldrsb	x1, [x14, x0]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldrsb	x7, [x2, x0]
               	add	x8, x0, #0x1
               	ldrsb	x8, [x2, x8]
               	b	<addr>
               	sub	x1, x1, #0xf
               	ldrsb	x1, [x3, x1]
               	b	<addr>
               	sub	x6, x1, #0x10
               	ldrsb	x6, [x3, x6]
               	b	<addr>
               	ldrsb	x4, [x2, x5]
               	add	x5, x5, #0x8
               	ldrsb	x5, [x2, x5]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	orr	x20, x20, x0, lsl #1
               	add	x2, sp, #0x98
               	mov	x0, #0x7e81             // =32385
               	add	x3, sp, #0x88
               	mov	x1, #0x42c2             // =17090
               	strh	w0, [sp, #0x98]
               	strh	w1, [sp, #0x88]
               	mov	x0, #0x4fe              // =1278
               	mov	x1, #0xcf3              // =3315
               	strh	w0, [sp, #0x9a]
               	strh	w1, [sp, #0x8a]
               	mov	x1, #0x1                // =1
               	mov	x4, #0x8778             // =34680
               	mov	x0, #0x0                // =0
               	strh	w1, [sp, #0x9c]
               	strh	w4, [sp, #0x8c]
               	mov	x1, #0x37ff             // =14335
               	mov	x4, #0x6f8              // =1784
               	strh	w1, [sp, #0x9e]
               	strh	w4, [sp, #0x8e]
               	ldr	d0, [sp, #0x98]
               	ldr	d1, [sp, #0x88]
               	zip1	v2.8b, v0.8b, v1.8b
               	add	x9, sp, #0xa0
               	str	d2, [sp, #0xa0]
               	zip2	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0xa8]
               	uzp1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0xb0]
               	uzp2	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0xb8]
               	trn1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0xc0]
               	trn2	v0.8b, v0.8b, v1.8b
               	str	d0, [sp, #0xc8]
               	add	x10, x9, #0x8
               	add	x11, x9, #0x10
               	add	x12, x9, #0x18
               	add	x13, x9, #0x20
               	add	x14, x9, #0x28
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldrb	w4, [x3, x5]
               	add	x5, x5, #0x4
               	ldrb	w5, [x3, x5]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	ldrb	w6, [x2, x1]
               	add	x8, x1, #0x1
               	cmp	w8, #0x8
               	b.ge	<addr>
               	ldrb	w1, [x2, x8]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldrb	w7, [x3, x7]
               	ldrb	w8, [x3, x0]
               	ldrb	w15, [x9, x0]
               	cmp	w15, w4
               	b.ne	<addr>
               	ldrb	w4, [x10, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrb	w4, [x11, x0]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldrb	w4, [x12, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrb	w1, [x13, x0]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldrb	w1, [x14, x0]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldrb	w7, [x2, x0]
               	add	x8, x0, #0x1
               	ldrb	w8, [x2, x8]
               	b	<addr>
               	sub	x1, x1, #0x7
               	ldrb	w1, [x3, x1]
               	b	<addr>
               	sub	x6, x1, #0x8
               	ldrb	w6, [x3, x6]
               	b	<addr>
               	ldrb	w4, [x2, x5]
               	add	x5, x5, #0x4
               	ldrb	w5, [x2, x5]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	orr	x20, x20, x0, lsl #2
               	add	x2, sp, #0x90
               	add	x3, sp, #0xc0
               	mov	x0, #0x7e81             // =32385
               	movk	x0, #0x4fe, lsl #16
               	mov	x1, #0x42c2             // =17090
               	movk	x1, #0xcf3, lsl #16
               	str	w0, [sp, #0x90]
               	str	w1, [sp, #0xc0]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	movk	x1, #0x37ff, lsl #16
               	mov	x4, #0x8778             // =34680
               	movk	x4, #0x6f8, lsl #16
               	str	w1, [sp, #0x94]
               	str	w4, [sp, #0xc4]
               	mov	x1, #0xfb9d             // =64413
               	movk	x1, #0x7b84, lsl #16
               	mov	x4, #0x545c             // =21596
               	movk	x4, #0x2ab, lsl #16
               	str	w1, [sp, #0x98]
               	str	w4, [sp, #0xc8]
               	mov	x1, #0xf807             // =63495
               	movk	x1, #0x41c1, lsl #16
               	mov	x4, #0xfd07             // =64775
               	movk	x4, #0x827d, lsl #16
               	str	w1, [sp, #0x9c]
               	str	w4, [sp, #0xcc]
               	ldr	q0, [sp, #0x90]
               	ldr	q1, [sp, #0xc0]
               	zip1	v2.16b, v0.16b, v1.16b
               	add	x9, sp, #0x10
               	str	q2, [sp, #0x10]
               	zip2	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x20]
               	uzp1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x30]
               	uzp2	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x40]
               	trn1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x50]
               	trn2	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x60]
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldrb	w4, [x3, x5]
               	add	x5, x5, #0x8
               	ldrb	w5, [x3, x5]
               	cmp	w1, #0x10
               	b.ge	<addr>
               	ldrb	w6, [x2, x1]
               	add	x8, x1, #0x1
               	cmp	w8, #0x10
               	b.ge	<addr>
               	ldrb	w1, [x2, x8]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldrb	w7, [x3, x7]
               	ldrb	w8, [x3, x0]
               	ldrb	w15, [x9, x0]
               	cmp	w15, w4
               	b.ne	<addr>
               	ldrb	w4, [x10, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrb	w4, [x11, x0]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldrb	w4, [x12, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrb	w1, [x13, x0]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldrb	w1, [x14, x0]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldrb	w7, [x2, x0]
               	add	x8, x0, #0x1
               	ldrb	w8, [x2, x8]
               	b	<addr>
               	sub	x1, x1, #0xf
               	ldrb	w1, [x3, x1]
               	b	<addr>
               	sub	x6, x1, #0x10
               	ldrb	w6, [x3, x6]
               	b	<addr>
               	ldrb	w4, [x2, x5]
               	add	x5, x5, #0x8
               	ldrb	w5, [x2, x5]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	orr	x20, x20, x0, lsl #3
               	mov	x0, #0x181              // =385
               	movk	x0, #0x17e, lsl #16
               	mov	x1, #0x3c2              // =962
               	movk	x1, #0x142, lsl #16
               	str	w0, [sp, #0x98]
               	str	w1, [sp, #0x88]
               	mov	x0, #0x2fe              // =766
               	movk	x0, #0x4, lsl #16
               	mov	x1, #0x4f3              // =1267
               	movk	x1, #0xc, lsl #16
               	str	w0, [sp, #0x9c]
               	str	w1, [sp, #0x8c]
               	ldr	d0, [sp, #0x98]
               	ldr	d1, [sp, #0x88]
               	zip1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xa0]
               	zip2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xa8]
               	uzp1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xb0]
               	uzp2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xb8]
               	trn1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xc0]
               	trn2	v0.4h, v0.4h, v1.4h
               	str	d0, [sp, #0xc8]
               	add	x2, sp, #0x88
               	add	x3, sp, #0x98
               	add	x9, sp, #0xa0
               	add	x11, x9, #0x8
               	add	x12, x9, #0x10
               	add	x13, x9, #0x18
               	add	x14, x9, #0x20
               	add	x15, x9, #0x28
               	mov	x0, #0x0                // =0
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldrsh	x4, [x2, x5, lsl #1]
               	add	x5, x5, #0x2
               	ldrsh	x5, [x2, x5, lsl #1]
               	cmp	w1, #0x4
               	b.ge	<addr>
               	ldrsh	x6, [x3, x1, lsl #1]
               	add	x8, x1, #0x1
               	cmp	w8, #0x4
               	b.ge	<addr>
               	ldrsh	x1, [x3, x8, lsl #1]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldrsh	x7, [x2, x7, lsl #1]
               	ldrsh	x8, [x2, x0, lsl #1]
               	ldrsh	x10, [x9, x0, lsl #1]
               	cmp	w10, w4
               	b.ne	<addr>
               	ldrsh	x4, [x11, x0, lsl #1]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrsh	x4, [x12, x0, lsl #1]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldrsh	x4, [x13, x0, lsl #1]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrsh	x1, [x14, x0, lsl #1]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldrsh	x1, [x15, x0, lsl #1]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldrsh	x7, [x3, x0, lsl #1]
               	add	x8, x0, #0x1
               	ldrsh	x8, [x3, x8, lsl #1]
               	b	<addr>
               	sub	x1, x1, #0x3
               	ldrsh	x1, [x2, x1, lsl #1]
               	b	<addr>
               	sub	x6, x1, #0x4
               	ldrsh	x6, [x2, x6, lsl #1]
               	b	<addr>
               	ldrsh	x4, [x3, x5, lsl #1]
               	add	x5, x5, #0x2
               	ldrsh	x5, [x3, x5, lsl #1]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	orr	x20, x20, x0, lsl #4
               	add	x2, sp, #0x90
               	add	x3, sp, #0xc0
               	mov	x0, #0x181              // =385
               	movk	x0, #0x17e, lsl #16
               	movk	x0, #0x2fe, lsl #32
               	movk	x0, #0x4, lsl #48
               	mov	x1, #0x3c2              // =962
               	movk	x1, #0x142, lsl #16
               	movk	x1, #0x4f3, lsl #32
               	movk	x1, #0xc, lsl #48
               	str	x0, [sp, #0x90]
               	str	x1, [sp, #0xc0]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x100, lsl #16
               	movk	x0, #0x1ff, lsl #32
               	movk	x0, #0x37, lsl #48
               	mov	x1, #0x278              // =632
               	movk	x1, #0x287, lsl #16
               	movk	x1, #0x4f8, lsl #32
               	movk	x1, #0x106, lsl #48
               	str	x0, [sp, #0x98]
               	str	x1, [sp, #0xc8]
               	ldr	q0, [sp, #0x90]
               	ldr	q1, [sp, #0xc0]
               	zip1	v2.8h, v0.8h, v1.8h
               	add	x9, sp, #0x10
               	str	q2, [sp, #0x10]
               	zip2	v2.8h, v0.8h, v1.8h
               	str	q2, [sp, #0x20]
               	uzp1	v2.8h, v0.8h, v1.8h
               	str	q2, [sp, #0x30]
               	uzp2	v2.8h, v0.8h, v1.8h
               	str	q2, [sp, #0x40]
               	trn1	v2.8h, v0.8h, v1.8h
               	str	q2, [sp, #0x50]
               	trn2	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x60]
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	mov	x0, #0x0                // =0
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldrsh	x4, [x3, x5, lsl #1]
               	add	x5, x5, #0x4
               	ldrsh	x5, [x3, x5, lsl #1]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	ldrsh	x6, [x2, x1, lsl #1]
               	add	x8, x1, #0x1
               	cmp	w8, #0x8
               	b.ge	<addr>
               	ldrsh	x1, [x2, x8, lsl #1]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldrsh	x7, [x3, x7, lsl #1]
               	ldrsh	x8, [x3, x0, lsl #1]
               	ldrsh	x15, [x9, x0, lsl #1]
               	cmp	w15, w4
               	b.ne	<addr>
               	ldrsh	x4, [x10, x0, lsl #1]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrsh	x4, [x11, x0, lsl #1]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldrsh	x4, [x12, x0, lsl #1]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrsh	x1, [x13, x0, lsl #1]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldrsh	x1, [x14, x0, lsl #1]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldrsh	x7, [x2, x0, lsl #1]
               	add	x8, x0, #0x1
               	ldrsh	x8, [x2, x8, lsl #1]
               	b	<addr>
               	sub	x1, x1, #0x7
               	ldrsh	x1, [x3, x1, lsl #1]
               	b	<addr>
               	sub	x6, x1, #0x8
               	ldrsh	x6, [x3, x6, lsl #1]
               	b	<addr>
               	ldrsh	x4, [x2, x5, lsl #1]
               	add	x5, x5, #0x4
               	ldrsh	x5, [x2, x5, lsl #1]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	orr	x20, x20, x0, lsl #5
               	mov	x0, #0x181              // =385
               	movk	x0, #0x17e, lsl #16
               	mov	x1, #0x3c2              // =962
               	movk	x1, #0x142, lsl #16
               	str	w0, [sp, #0x98]
               	str	w1, [sp, #0x88]
               	mov	x0, #0x2fe              // =766
               	movk	x0, #0x4, lsl #16
               	mov	x1, #0x4f3              // =1267
               	movk	x1, #0xc, lsl #16
               	str	w0, [sp, #0x9c]
               	str	w1, [sp, #0x8c]
               	ldr	d0, [sp, #0x98]
               	ldr	d1, [sp, #0x88]
               	zip1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xa0]
               	zip2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xa8]
               	uzp1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xb0]
               	uzp2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xb8]
               	trn1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0xc0]
               	trn2	v0.4h, v0.4h, v1.4h
               	str	d0, [sp, #0xc8]
               	add	x2, sp, #0x88
               	add	x3, sp, #0x98
               	add	x9, sp, #0xa0
               	add	x11, x9, #0x8
               	add	x12, x9, #0x10
               	add	x13, x9, #0x18
               	add	x14, x9, #0x20
               	add	x15, x9, #0x28
               	mov	x0, #0x0                // =0
               	lsr	x5, x0, #1
               	and	x7, x0, #0x1
               	lsl	x1, x0, #1
               	cbz	x7, <addr>
               	ldrh	w4, [x2, x5, lsl #1]
               	add	x5, x5, #0x2
               	ldrh	w5, [x2, x5, lsl #1]
               	cmp	w1, #0x4
               	b.ge	<addr>
               	ldrh	w6, [x3, x1, lsl #1]
               	add	x8, x1, #0x1
               	cmp	w8, #0x4
               	b.ge	<addr>
               	ldrh	w1, [x3, x8, lsl #1]
               	cbz	x7, <addr>
               	sub	x7, x0, #0x1
               	ldrh	w7, [x2, x7, lsl #1]
               	ldrh	w8, [x2, x0, lsl #1]
               	ldrh	w10, [x9, x0, lsl #1]
               	cmp	w10, w4
               	b.ne	<addr>
               	ldrh	w4, [x11, x0, lsl #1]
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrh	w4, [x12, x0, lsl #1]
               	cmp	w4, w6
               	b.ne	<addr>
               	ldrh	w4, [x13, x0, lsl #1]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrh	w1, [x14, x0, lsl #1]
               	cmp	w1, w7
               	b.ne	<addr>
               	ldrh	w1, [x15, x0, lsl #1]
               	cmp	w1, w8
               	b.eq	<addr>
               	b	<addr>
               	ldrh	w7, [x3, x0, lsl #1]
               	add	x8, x0, #0x1
               	ldrh	w8, [x3, x8, lsl #1]
               	b	<addr>
               	sub	x1, x1, #0x3
               	ldrh	w1, [x2, x1, lsl #1]
               	b	<addr>
               	sub	x6, x1, #0x4
               	ldrh	w6, [x2, x6, lsl #1]
               	b	<addr>
               	ldrh	w4, [x3, x5, lsl #1]
               	add	x5, x5, #0x2
               	ldrh	w5, [x3, x5, lsl #1]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	orr	x20, x20, x0, lsl #6
               	bl	<addr>
               	orr	x20, x20, x0, lsl #7
               	bl	<addr>
               	orr	x20, x20, x0, lsl #8
               	bl	<addr>
               	orr	x20, x20, x0, lsl #9
               	bl	<addr>
               	orr	x20, x20, x0, lsl #10
               	bl	<addr>
               	orr	x20, x20, x0, lsl #11
               	bl	<addr>
               	orr	x20, x20, x0, lsl #12
               	bl	<addr>
               	orr	x20, x20, x0, lsl #13
               	bl	<addr>
               	orr	x10, x20, x0, lsl #14
               	add	x6, sp, #0x90
               	mov	x0, #0x7f80             // =32640
               	add	x5, sp, #0xc0
               	mov	x1, #0x8081             // =32897
               	strh	w0, [sp, #0x90]
               	strh	w1, [sp, #0xc0]
               	mov	x1, #0x1ff              // =511
               	mov	x0, #0x0                // =0
               	mov	x2, #0x200              // =512
               	strh	w1, [sp, #0x92]
               	strh	w2, [sp, #0xc2]
               	mov	x1, #0x5500             // =21760
               	mov	x2, #0x5601             // =22017
               	strh	w1, [sp, #0x94]
               	strh	w2, [sp, #0xc4]
               	mov	x1, #0x12aa             // =4778
               	mov	x2, #0x13ab             // =5035
               	strh	w1, [sp, #0x96]
               	strh	w2, [sp, #0xc6]
               	mov	x1, #0xfe34             // =65076
               	mov	x2, #0xff35             // =65333
               	strh	w1, [sp, #0x98]
               	strh	w2, [sp, #0xc8]
               	mov	x1, #0x7e81             // =32385
               	mov	x2, #0x7f82             // =32642
               	strh	w1, [sp, #0x9a]
               	strh	w2, [sp, #0xca]
               	mov	x1, #0xfd02             // =64770
               	mov	x2, #0xfe03             // =65027
               	strh	w1, [sp, #0x9c]
               	strh	w2, [sp, #0xcc]
               	mov	x1, #0xc040             // =49216
               	mov	x2, #0xc141             // =49473
               	strh	w1, [sp, #0x9e]
               	strh	w2, [sp, #0xce]
               	ldr	q0, [sp, #0x90]
               	ldr	q1, [sp, #0xc0]
               	fmov	d2, d0
               	fmov	d3, d1
               	fmov	d4, d0
               	fmov	d5, d1
               	ext	v1.16b, v0.16b, v1.16b, #0x5
               	add	x2, sp, #0x10
               	str	q1, [sp, #0x10]
               	ext	v1.8b, v2.8b, v3.8b, #0x3
               	add	x7, sp, #0x78
               	str	d1, [sp, #0x78]
               	ext	v1.8b, v4.8b, v5.8b, #0x6
               	add	x8, sp, #0x80
               	str	d1, [sp, #0x80]
               	umov	w11, v0.h[3]
               	add	x9, sp, #0x88
               	ldr	x16, [x5]
               	str	x16, [x9]
               	ldrb	w3, [x2, x0]
               	add	x1, x0, #0x5
               	cmp	w1, #0x10
               	b.ge	<addr>
               	ldrb	w1, [x6, x1]
               	cmp	w3, w1
               	b.eq	<addr>
               	b	<addr>
               	sub	x1, x0, #0xb
               	ldrb	w1, [x5, x1]
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x7, x0]
               	add	x1, x0, #0x3
               	cmp	w1, #0x8
               	b.ge	<addr>
               	ldrb	w1, [x6, x1]
               	cmp	w2, w1
               	b.eq	<addr>
               	b	<addr>
               	sub	x1, x0, #0x5
               	ldrb	w1, [x5, x1]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	sxth	x2, w11
               	mov	x0, #0x0                // =0
               	ldrsh	x3, [x8, x0, lsl #1]
               	add	x1, x0, #0x3
               	cmp	w1, #0x4
               	b.ge	<addr>
               	mov	x1, x2
               	cmp	w3, w1
               	b.eq	<addr>
               	b	<addr>
               	sub	x1, x0, #0x1
               	ldrsh	x1, [x9, x1, lsl #1]
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x16, <addr>
               	ldr	q0, [x16, #0x60]
               	fmov	d1, d0
               	fmov	d2, #2.50000000
               	fcmp	d1, d2
               	mov	x0, #0x1                // =1
               	b.ne	<addr>
               	mov	d0, v0.d[1]
               	fmov	d1, #3.50000000
               	fcmp	d0, d1
               	cset	x0, ne
               	orr	x20, x10, x0, lsl #15
               	bl	<addr>
               	orr	x20, x20, x0, lsl #16
               	bl	<addr>
               	orr	x0, x20, x0, lsl #17
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x20, [sp], #0xe0
               	ret
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x20, #0x1               // =1
               	b	<addr>
