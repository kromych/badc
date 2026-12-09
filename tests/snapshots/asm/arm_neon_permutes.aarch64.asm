
arm_neon_permutes.aarch64:	file format elf64-littleaarch64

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

<check_s8q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x7e81             // =32385
               	mov	x1, #0x42c2             // =17090
               	strh	w0, [sp, #0x60]
               	strh	w1, [sp, #0x70]
               	mov	x0, #0x4fe              // =1278
               	mov	x1, #0xcf3              // =3315
               	strh	w0, [sp, #0x62]
               	strh	w1, [sp, #0x72]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x8778             // =34680
               	strh	w0, [sp, #0x64]
               	strh	w1, [sp, #0x74]
               	mov	x0, #0x37ff             // =14335
               	mov	x1, #0x6f8              // =1784
               	strh	w0, [sp, #0x66]
               	strh	w1, [sp, #0x76]
               	mov	x0, #0xfb9d             // =64413
               	mov	x1, #0x545c             // =21596
               	strh	w0, [sp, #0x68]
               	strh	w1, [sp, #0x78]
               	mov	x0, #0x7b84             // =31620
               	mov	x1, #0x2ab              // =683
               	strh	w0, [sp, #0x6a]
               	strh	w1, [sp, #0x7a]
               	mov	x0, #0xf807             // =63495
               	mov	x1, #0xfd07             // =64775
               	strh	w0, [sp, #0x6c]
               	strh	w1, [sp, #0x7c]
               	mov	x0, #0x41c1             // =16833
               	mov	x1, #0x827d             // =33405
               	strh	w0, [sp, #0x6e]
               	strh	w1, [sp, #0x7e]
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	zip1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp]
               	zip2	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x10]
               	uzp1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x20]
               	uzp2	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x30]
               	trn1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x40]
               	trn2	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x50]
               	mov	x0, #0x0                // =0
               	mov	x9, sp
               	add	x2, sp, #0x60
               	add	x3, sp, #0x70
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldrsb	x5, [x3, x6]
               	cbz	x1, <addr>
               	add	x6, x6, #0x8
               	ldrsb	x6, [x3, x6]
               	cmp	w4, #0x10
               	b.ge	<addr>
               	ldrsb	x7, [x2, x4]
               	add	x4, x4, #0x1
               	cmp	w4, #0x10
               	b.ge	<addr>
               	ldrsb	x4, [x2, x4]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldrsb	x8, [x3, x8]
               	cbz	x1, <addr>
               	ldrsb	x1, [x3, x0]
               	ldrsb	x15, [x9, x0]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldrsb	x5, [x10, x0]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsb	x5, [x11, x0]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrsb	x5, [x12, x0]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldrsb	x4, [x13, x0]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldrsb	x4, [x14, x0]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldrsb	x1, [x2, x1]
               	b	<addr>
               	ldrsb	x8, [x2, x0]
               	b	<addr>
               	sub	x4, x4, #0x10
               	ldrsb	x4, [x3, x4]
               	b	<addr>
               	sub	x7, x4, #0x10
               	ldrsb	x7, [x3, x7]
               	b	<addr>
               	add	x6, x6, #0x8
               	ldrsb	x6, [x2, x6]
               	b	<addr>
               	ldrsb	x5, [x2, x6]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u8q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x7e81             // =32385
               	mov	x1, #0x42c2             // =17090
               	strh	w0, [sp, #0x60]
               	strh	w1, [sp, #0x70]
               	mov	x0, #0x4fe              // =1278
               	mov	x1, #0xcf3              // =3315
               	strh	w0, [sp, #0x62]
               	strh	w1, [sp, #0x72]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x8778             // =34680
               	strh	w0, [sp, #0x64]
               	strh	w1, [sp, #0x74]
               	mov	x0, #0x37ff             // =14335
               	mov	x1, #0x6f8              // =1784
               	strh	w0, [sp, #0x66]
               	strh	w1, [sp, #0x76]
               	mov	x0, #0xfb9d             // =64413
               	mov	x1, #0x545c             // =21596
               	strh	w0, [sp, #0x68]
               	strh	w1, [sp, #0x78]
               	mov	x0, #0x7b84             // =31620
               	mov	x1, #0x2ab              // =683
               	strh	w0, [sp, #0x6a]
               	strh	w1, [sp, #0x7a]
               	mov	x0, #0xf807             // =63495
               	mov	x1, #0xfd07             // =64775
               	strh	w0, [sp, #0x6c]
               	strh	w1, [sp, #0x7c]
               	mov	x0, #0x41c1             // =16833
               	mov	x1, #0x827d             // =33405
               	strh	w0, [sp, #0x6e]
               	strh	w1, [sp, #0x7e]
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	zip1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp]
               	zip2	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x10]
               	uzp1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x20]
               	uzp2	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x30]
               	trn1	v2.16b, v0.16b, v1.16b
               	str	q2, [sp, #0x40]
               	trn2	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x50]
               	mov	x0, #0x0                // =0
               	mov	x9, sp
               	add	x2, sp, #0x60
               	add	x3, sp, #0x70
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldrb	w5, [x3, x6]
               	cbz	x1, <addr>
               	add	x6, x6, #0x8
               	ldrb	w6, [x3, x6]
               	cmp	w4, #0x10
               	b.ge	<addr>
               	ldrb	w7, [x2, x4]
               	add	x4, x4, #0x1
               	cmp	w4, #0x10
               	b.ge	<addr>
               	ldrb	w4, [x2, x4]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldrb	w8, [x3, x8]
               	cbz	x1, <addr>
               	ldrb	w1, [x3, x0]
               	ldrb	w15, [x9, x0]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldrb	w5, [x10, x0]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrb	w5, [x11, x0]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrb	w5, [x12, x0]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldrb	w4, [x13, x0]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldrb	w4, [x14, x0]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldrb	w1, [x2, x1]
               	b	<addr>
               	ldrb	w8, [x2, x0]
               	b	<addr>
               	sub	x4, x4, #0x10
               	ldrb	w4, [x3, x4]
               	b	<addr>
               	sub	x7, x4, #0x10
               	ldrb	w7, [x3, x7]
               	b	<addr>
               	add	x6, x6, #0x8
               	ldrb	w6, [x2, x6]
               	b	<addr>
               	ldrb	w5, [x2, x6]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, #0x181              // =385
               	strh	w0, [sp]
               	mov	x0, #0x3c2              // =962
               	strh	w0, [sp, #0x8]
               	mov	x0, #0x17e              // =382
               	strh	w0, [sp, #0x2]
               	mov	x0, #0x142              // =322
               	strh	w0, [sp, #0xa]
               	mov	x0, #0x2fe              // =766
               	strh	w0, [sp, #0x4]
               	mov	x0, #0x4f3              // =1267
               	strh	w0, [sp, #0xc]
               	mov	x0, #0x4                // =4
               	strh	w0, [sp, #0x6]
               	mov	x0, #0xc                // =12
               	strh	w0, [sp, #0xe]
               	ldr	d0, [sp]
               	ldr	d1, [sp, #0x8]
               	zip1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x10]
               	zip2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x18]
               	uzp1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x20]
               	uzp2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x28]
               	trn1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x30]
               	trn2	v0.4h, v0.4h, v1.4h
               	str	d0, [sp, #0x38]
               	mov	x0, #0x0                // =0
               	mov	x2, sp
               	add	x3, sp, #0x8
               	add	x9, sp, #0x10
               	add	x10, x9, #0x8
               	add	x11, x9, #0x10
               	add	x12, x9, #0x18
               	add	x13, x9, #0x20
               	add	x14, x9, #0x28
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldrsh	x5, [x3, x6, lsl #1]
               	cbz	x1, <addr>
               	add	x6, x6, #0x2
               	ldrsh	x6, [x3, x6, lsl #1]
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldrsh	x7, [x2, x4, lsl #1]
               	add	x4, x4, #0x1
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldrsh	x4, [x2, x4, lsl #1]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldrsh	x8, [x3, x8, lsl #1]
               	cbz	x1, <addr>
               	ldrsh	x1, [x3, x0, lsl #1]
               	ldrsh	x15, [x9, x0, lsl #1]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldrsh	x5, [x10, x0, lsl #1]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsh	x5, [x11, x0, lsl #1]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrsh	x5, [x12, x0, lsl #1]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldrsh	x4, [x13, x0, lsl #1]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldrsh	x4, [x14, x0, lsl #1]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldrsh	x1, [x2, x1, lsl #1]
               	b	<addr>
               	ldrsh	x8, [x2, x0, lsl #1]
               	b	<addr>
               	sub	x4, x4, #0x4
               	ldrsh	x4, [x3, x4, lsl #1]
               	b	<addr>
               	sub	x7, x4, #0x4
               	ldrsh	x7, [x3, x7, lsl #1]
               	b	<addr>
               	add	x6, x6, #0x2
               	ldrsh	x6, [x2, x6, lsl #1]
               	b	<addr>
               	ldrsh	x5, [x2, x6, lsl #1]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s16q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x181              // =385
               	strh	w0, [sp, #0x60]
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
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	zip1	v2.8h, v0.8h, v1.8h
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
               	mov	x9, sp
               	add	x2, sp, #0x60
               	add	x3, sp, #0x70
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldrsh	x5, [x3, x6, lsl #1]
               	cbz	x1, <addr>
               	add	x6, x6, #0x4
               	ldrsh	x6, [x3, x6, lsl #1]
               	cmp	w4, #0x8
               	b.ge	<addr>
               	ldrsh	x7, [x2, x4, lsl #1]
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.ge	<addr>
               	ldrsh	x4, [x2, x4, lsl #1]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldrsh	x8, [x3, x8, lsl #1]
               	cbz	x1, <addr>
               	ldrsh	x1, [x3, x0, lsl #1]
               	ldrsh	x15, [x9, x0, lsl #1]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldrsh	x5, [x10, x0, lsl #1]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsh	x5, [x11, x0, lsl #1]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrsh	x5, [x12, x0, lsl #1]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldrsh	x4, [x13, x0, lsl #1]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldrsh	x4, [x14, x0, lsl #1]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldrsh	x1, [x2, x1, lsl #1]
               	b	<addr>
               	ldrsh	x8, [x2, x0, lsl #1]
               	b	<addr>
               	sub	x4, x4, #0x8
               	ldrsh	x4, [x3, x4, lsl #1]
               	b	<addr>
               	sub	x7, x4, #0x8
               	ldrsh	x7, [x3, x7, lsl #1]
               	b	<addr>
               	add	x6, x6, #0x4
               	ldrsh	x6, [x2, x6, lsl #1]
               	b	<addr>
               	ldrsh	x5, [x2, x6, lsl #1]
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

<check_u16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, #0x181              // =385
               	strh	w0, [sp]
               	mov	x0, #0x3c2              // =962
               	strh	w0, [sp, #0x8]
               	mov	x0, #0x17e              // =382
               	strh	w0, [sp, #0x2]
               	mov	x0, #0x142              // =322
               	strh	w0, [sp, #0xa]
               	mov	x0, #0x2fe              // =766
               	strh	w0, [sp, #0x4]
               	mov	x0, #0x4f3              // =1267
               	strh	w0, [sp, #0xc]
               	mov	x0, #0x4                // =4
               	strh	w0, [sp, #0x6]
               	mov	x0, #0xc                // =12
               	strh	w0, [sp, #0xe]
               	ldr	d0, [sp]
               	ldr	d1, [sp, #0x8]
               	zip1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x10]
               	zip2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x18]
               	uzp1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x20]
               	uzp2	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x28]
               	trn1	v2.4h, v0.4h, v1.4h
               	str	d2, [sp, #0x30]
               	trn2	v0.4h, v0.4h, v1.4h
               	str	d0, [sp, #0x38]
               	mov	x0, #0x0                // =0
               	mov	x2, sp
               	add	x3, sp, #0x8
               	add	x9, sp, #0x10
               	add	x10, x9, #0x8
               	add	x11, x9, #0x10
               	add	x12, x9, #0x18
               	add	x13, x9, #0x20
               	add	x14, x9, #0x28
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldrh	w5, [x3, x6, lsl #1]
               	cbz	x1, <addr>
               	add	x6, x6, #0x2
               	ldrh	w6, [x3, x6, lsl #1]
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldrh	w7, [x2, x4, lsl #1]
               	add	x4, x4, #0x1
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldrh	w4, [x2, x4, lsl #1]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldrh	w8, [x3, x8, lsl #1]
               	cbz	x1, <addr>
               	ldrh	w1, [x3, x0, lsl #1]
               	ldrh	w15, [x9, x0, lsl #1]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldrh	w5, [x10, x0, lsl #1]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrh	w5, [x11, x0, lsl #1]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrh	w5, [x12, x0, lsl #1]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldrh	w4, [x13, x0, lsl #1]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldrh	w4, [x14, x0, lsl #1]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldrh	w1, [x2, x1, lsl #1]
               	b	<addr>
               	ldrh	w8, [x2, x0, lsl #1]
               	b	<addr>
               	sub	x4, x4, #0x4
               	ldrh	w4, [x3, x4, lsl #1]
               	b	<addr>
               	sub	x7, x4, #0x4
               	ldrh	w7, [x3, x7, lsl #1]
               	b	<addr>
               	add	x6, x6, #0x2
               	ldrh	w6, [x2, x6, lsl #1]
               	b	<addr>
               	ldrh	w5, [x2, x6, lsl #1]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u16q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x181              // =385
               	strh	w0, [sp, #0x60]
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
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	zip1	v2.8h, v0.8h, v1.8h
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
               	mov	x9, sp
               	add	x2, sp, #0x60
               	add	x3, sp, #0x70
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldrh	w5, [x3, x6, lsl #1]
               	cbz	x1, <addr>
               	add	x6, x6, #0x4
               	ldrh	w6, [x3, x6, lsl #1]
               	cmp	w4, #0x8
               	b.ge	<addr>
               	ldrh	w7, [x2, x4, lsl #1]
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.ge	<addr>
               	ldrh	w4, [x2, x4, lsl #1]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldrh	w8, [x3, x8, lsl #1]
               	cbz	x1, <addr>
               	ldrh	w1, [x3, x0, lsl #1]
               	ldrh	w15, [x9, x0, lsl #1]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldrh	w5, [x10, x0, lsl #1]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrh	w5, [x11, x0, lsl #1]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrh	w5, [x12, x0, lsl #1]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldrh	w4, [x13, x0, lsl #1]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldrh	w4, [x14, x0, lsl #1]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldrh	w1, [x2, x1, lsl #1]
               	b	<addr>
               	ldrh	w8, [x2, x0, lsl #1]
               	b	<addr>
               	sub	x4, x4, #0x8
               	ldrh	w4, [x3, x4, lsl #1]
               	b	<addr>
               	sub	x7, x4, #0x8
               	ldrh	w7, [x3, x7, lsl #1]
               	b	<addr>
               	add	x6, x6, #0x4
               	ldrh	w6, [x2, x6, lsl #1]
               	b	<addr>
               	ldrh	w5, [x2, x6, lsl #1]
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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, #0x181              // =385
               	movk	x0, #0x17e, lsl #32
               	mov	x1, #0x3c2              // =962
               	movk	x1, #0x142, lsl #32
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	d0, [sp]
               	ldr	d1, [sp, #0x8]
               	zip1	v2.2s, v0.2s, v1.2s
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
               	mov	x8, sp
               	add	x9, sp, #0x8
               	add	x7, sp, #0x10
               	add	x10, x7, #0x8
               	add	x11, x7, #0x10
               	add	x12, x7, #0x18
               	add	x13, x7, #0x20
               	add	x14, x7, #0x28
               	lsl	x4, x0, #1
               	cbz	x0, <addr>
               	ldrsw	x1, [sp, #0x8]
               	cbz	x0, <addr>
               	ldrsw	x2, [sp, #0xc]
               	cmp	w4, #0x2
               	b.ge	<addr>
               	ldrsw	x3, [x8, x4, lsl #2]
               	add	x4, x4, #0x1
               	cmp	w4, #0x2
               	b.ge	<addr>
               	ldrsw	x4, [sp, #0x4]
               	cbz	x0, <addr>
               	sub	x5, x0, #0x1
               	ldrsw	x5, [x9, x5, lsl #2]
               	cbz	x0, <addr>
               	ldrsw	x6, [x9, x0, lsl #2]
               	ldrsw	x15, [x7, x0, lsl #2]
               	cmp	w15, w1
               	b.ne	<addr>
               	ldrsw	x1, [x10, x0, lsl #2]
               	cmp	w1, w2
               	b.ne	<addr>
               	ldrsw	x1, [x11, x0, lsl #2]
               	cmp	w1, w3
               	b.ne	<addr>
               	ldrsw	x1, [x12, x0, lsl #2]
               	cmp	w1, w4
               	b.ne	<addr>
               	ldrsw	x1, [x13, x0, lsl #2]
               	cmp	w1, w5
               	b.ne	<addr>
               	ldrsw	x1, [x14, x0, lsl #2]
               	cmp	w1, w6
               	b.eq	<addr>
               	b	<addr>
               	add	x6, x0, #0x1
               	ldrsw	x6, [x8, x6, lsl #2]
               	b	<addr>
               	ldrsw	x5, [x8, x0, lsl #2]
               	b	<addr>
               	sub	x4, x4, #0x2
               	ldrsw	x4, [x9, x4, lsl #2]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	b	<addr>
               	ldrsw	x2, [sp, #0x4]
               	b	<addr>
               	ldrsw	x1, [sp]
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

<check_u32q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x181              // =385
               	str	w0, [sp, #0x60]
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
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	zip1	v2.4s, v0.4s, v1.4s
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
               	mov	x9, sp
               	add	x2, sp, #0x60
               	add	x3, sp, #0x70
               	add	x10, x9, #0x10
               	add	x11, x9, #0x20
               	add	x12, x9, #0x30
               	add	x13, x9, #0x40
               	add	x14, x9, #0x50
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldr	w5, [x3, x6, lsl #2]
               	cbz	x1, <addr>
               	add	x6, x6, #0x2
               	ldr	w6, [x3, x6, lsl #2]
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldr	w7, [x2, x4, lsl #2]
               	add	x4, x4, #0x1
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldr	w4, [x2, x4, lsl #2]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldr	w8, [x3, x8, lsl #2]
               	cbz	x1, <addr>
               	ldr	w1, [x3, x0, lsl #2]
               	ldr	w15, [x9, x0, lsl #2]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldr	w5, [x10, x0, lsl #2]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldr	w5, [x11, x0, lsl #2]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldr	w5, [x12, x0, lsl #2]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldr	w4, [x13, x0, lsl #2]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldr	w4, [x14, x0, lsl #2]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldr	w1, [x2, x1, lsl #2]
               	b	<addr>
               	ldr	w8, [x2, x0, lsl #2]
               	b	<addr>
               	sub	x4, x4, #0x4
               	ldr	w4, [x3, x4, lsl #2]
               	b	<addr>
               	sub	x7, x4, #0x4
               	ldr	w7, [x3, x7, lsl #2]
               	b	<addr>
               	add	x6, x6, #0x2
               	ldr	w6, [x2, x6, lsl #2]
               	b	<addr>
               	ldr	w5, [x2, x6, lsl #2]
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
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x68]
               	str	s0, [sp]
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x6c]
               	str	s0, [sp, #0x8]
               	mov	x16, #0x43bf0000        // =1136590848
               	fmov	s0, w16
               	str	s0, [sp, #0x4]
               	mov	x16, #0x43a10000        // =1134624768
               	fmov	s0, w16
               	str	s0, [sp, #0xc]
               	ldr	d0, [sp]
               	ldr	d1, [sp, #0x8]
               	zip1	v2.2s, v0.2s, v1.2s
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
               	mov	x3, sp
               	add	x4, sp, #0x8
               	add	x2, sp, #0x10
               	add	x5, x2, #0x8
               	add	x6, x2, #0x10
               	add	x7, x2, #0x18
               	add	x8, x2, #0x20
               	add	x9, x2, #0x28
               	lsl	x1, x0, #1
               	cbz	x0, <addr>
               	ldr	s0, [sp, #0x8]
               	cbz	x0, <addr>
               	ldr	s1, [sp, #0xc]
               	cmp	w1, #0x2
               	b.ge	<addr>
               	ldr	s2, [x3, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.ge	<addr>
               	ldr	s3, [sp, #0x4]
               	cbz	x0, <addr>
               	sub	x1, x0, #0x1
               	ldr	s4, [x4, x1, lsl #2]
               	cbz	x0, <addr>
               	ldr	s5, [x4, x0, lsl #2]
               	ldr	s6, [x2, x0, lsl #2]
               	fcmp	s6, s0
               	b.ne	<addr>
               	ldr	s0, [x5, x0, lsl #2]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	s0, [x6, x0, lsl #2]
               	fcmp	s0, s2
               	b.ne	<addr>
               	ldr	s0, [x7, x0, lsl #2]
               	fcmp	s0, s3
               	b.ne	<addr>
               	ldr	s0, [x8, x0, lsl #2]
               	fcmp	s0, s4
               	b.ne	<addr>
               	ldr	s0, [x9, x0, lsl #2]
               	fcmp	s0, s5
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldr	s5, [x3, x1, lsl #2]
               	b	<addr>
               	ldr	s4, [x3, x0, lsl #2]
               	b	<addr>
               	sub	x1, x1, #0x2
               	ldr	s3, [x4, x1, lsl #2]
               	b	<addr>
               	ldr	s2, [sp, #0x8]
               	b	<addr>
               	ldr	s1, [sp, #0x4]
               	b	<addr>
               	ldr	s0, [sp]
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
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x68]
               	str	s0, [sp, #0x60]
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x6c]
               	str	s0, [sp, #0x70]
               	mov	x16, #0x43bf0000        // =1136590848
               	fmov	s0, w16
               	str	s0, [sp, #0x64]
               	mov	x16, #0x43a10000        // =1134624768
               	fmov	s0, w16
               	str	s0, [sp, #0x74]
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x70]
               	str	s0, [sp, #0x68]
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x74]
               	str	s0, [sp, #0x78]
               	fmov	s0, #4.00000000
               	str	s0, [sp, #0x6c]
               	fmov	s0, #12.00000000
               	str	s0, [sp, #0x7c]
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	zip1	v2.4s, v0.4s, v1.4s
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
               	mov	x6, sp
               	add	x2, sp, #0x60
               	add	x3, sp, #0x70
               	add	x7, x6, #0x10
               	add	x8, x6, #0x20
               	add	x9, x6, #0x30
               	add	x10, x6, #0x40
               	add	x11, x6, #0x50
               	lsr	x5, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldr	s0, [x3, x5, lsl #2]
               	cbz	x1, <addr>
               	add	x5, x5, #0x2
               	ldr	s1, [x3, x5, lsl #2]
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldr	s2, [x2, x4, lsl #2]
               	add	x4, x4, #0x1
               	cmp	w4, #0x4
               	b.ge	<addr>
               	ldr	s3, [x2, x4, lsl #2]
               	cbz	x1, <addr>
               	sub	x4, x0, #0x1
               	ldr	s4, [x3, x4, lsl #2]
               	cbz	x1, <addr>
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
               	add	x1, x0, #0x1
               	ldr	s5, [x2, x1, lsl #2]
               	b	<addr>
               	ldr	s4, [x2, x0, lsl #2]
               	b	<addr>
               	sub	x4, x4, #0x4
               	ldr	s3, [x3, x4, lsl #2]
               	b	<addr>
               	sub	x5, x4, #0x4
               	ldr	s2, [x3, x5, lsl #2]
               	b	<addr>
               	add	x5, x5, #0x2
               	ldr	s1, [x2, x5, lsl #2]
               	b	<addr>
               	ldr	s0, [x2, x5, lsl #2]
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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x181              // =385
               	str	x0, [sp, #0x60]
               	mov	x0, #0x3c2              // =962
               	str	x0, [sp, #0x70]
               	mov	x0, #0x17e              // =382
               	str	x0, [sp, #0x68]
               	mov	x0, #0x142              // =322
               	str	x0, [sp, #0x78]
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	zip1	v2.2d, v0.2d, v1.2d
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
               	mov	x7, sp
               	add	x8, sp, #0x60
               	add	x9, sp, #0x70
               	add	x10, x7, #0x10
               	add	x11, x7, #0x20
               	add	x12, x7, #0x30
               	add	x13, x7, #0x40
               	add	x14, x7, #0x50
               	lsl	x4, x0, #1
               	cbz	x0, <addr>
               	ldr	x1, [sp, #0x70]
               	cbz	x0, <addr>
               	ldr	x2, [sp, #0x78]
               	cmp	w4, #0x2
               	b.ge	<addr>
               	ldr	x3, [x8, x4, lsl #3]
               	add	x4, x4, #0x1
               	cmp	w4, #0x2
               	b.ge	<addr>
               	ldr	x4, [sp, #0x68]
               	cbz	x0, <addr>
               	sub	x5, x0, #0x1
               	ldr	x5, [x9, x5, lsl #3]
               	cbz	x0, <addr>
               	ldr	x6, [x9, x0, lsl #3]
               	ldr	x15, [x7, x0, lsl #3]
               	cmp	x15, x1
               	b.ne	<addr>
               	ldr	x1, [x10, x0, lsl #3]
               	cmp	x1, x2
               	b.ne	<addr>
               	ldr	x1, [x11, x0, lsl #3]
               	cmp	x1, x3
               	b.ne	<addr>
               	ldr	x1, [x12, x0, lsl #3]
               	cmp	x1, x4
               	b.ne	<addr>
               	ldr	x1, [x13, x0, lsl #3]
               	cmp	x1, x5
               	b.ne	<addr>
               	ldr	x1, [x14, x0, lsl #3]
               	cmp	x1, x6
               	b.eq	<addr>
               	b	<addr>
               	add	x6, x0, #0x1
               	ldr	x6, [x8, x6, lsl #3]
               	b	<addr>
               	ldr	x5, [x8, x0, lsl #3]
               	b	<addr>
               	sub	x4, x4, #0x2
               	ldr	x4, [x9, x4, lsl #3]
               	b	<addr>
               	ldr	x3, [sp, #0x70]
               	b	<addr>
               	ldr	x2, [sp, #0x68]
               	b	<addr>
               	ldr	x1, [sp, #0x60]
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

<check_f64q>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x48]
               	str	d0, [sp, #0x60]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x50]
               	str	d0, [sp, #0x70]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x58]
               	str	d0, [sp, #0x68]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x60]
               	str	d0, [sp, #0x78]
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	zip1	v2.2d, v0.2d, v1.2d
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
               	mov	x2, sp
               	add	x3, sp, #0x60
               	add	x4, sp, #0x70
               	add	x5, x2, #0x10
               	add	x6, x2, #0x20
               	add	x7, x2, #0x30
               	add	x8, x2, #0x40
               	add	x9, x2, #0x50
               	lsl	x1, x0, #1
               	cbz	x0, <addr>
               	ldr	d0, [sp, #0x70]
               	cbz	x0, <addr>
               	ldr	d1, [sp, #0x78]
               	cmp	w1, #0x2
               	b.ge	<addr>
               	ldr	d2, [x3, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.ge	<addr>
               	ldr	d3, [sp, #0x68]
               	cbz	x0, <addr>
               	sub	x1, x0, #0x1
               	ldr	d4, [x4, x1, lsl #3]
               	cbz	x0, <addr>
               	ldr	d5, [x4, x0, lsl #3]
               	ldr	d6, [x2, x0, lsl #3]
               	fcmp	d6, d0
               	b.ne	<addr>
               	ldr	d0, [x5, x0, lsl #3]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x6, x0, lsl #3]
               	fcmp	d0, d2
               	b.ne	<addr>
               	ldr	d0, [x7, x0, lsl #3]
               	fcmp	d0, d3
               	b.ne	<addr>
               	ldr	d0, [x8, x0, lsl #3]
               	fcmp	d0, d4
               	b.ne	<addr>
               	ldr	d0, [x9, x0, lsl #3]
               	fcmp	d0, d5
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldr	d5, [x3, x1, lsl #3]
               	b	<addr>
               	ldr	d4, [x3, x0, lsl #3]
               	b	<addr>
               	sub	x1, x1, #0x2
               	ldr	d3, [x4, x1, lsl #3]
               	b	<addr>
               	ldr	d2, [sp, #0x70]
               	b	<addr>
               	ldr	d1, [sp, #0x68]
               	b	<addr>
               	ldr	d0, [sp, #0x60]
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
               	str	d2, [sp]
               	str	d3, [sp, #0x8]
               	uzp1	v2.4h, v0.4h, v1.4h
               	uzp2	v3.4h, v0.4h, v1.4h
               	add	x2, sp, #0x10
               	str	d2, [sp, #0x10]
               	str	d3, [sp, #0x18]
               	trn1	v2.4h, v0.4h, v1.4h
               	trn2	v3.4h, v0.4h, v1.4h
               	add	x3, sp, #0x20
               	str	d2, [sp, #0x20]
               	str	d3, [sp, #0x28]
               	zip1	v2.4h, v0.4h, v1.4h
               	add	x5, sp, #0x30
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
               	add	x4, sp, #0x60
               	ldr	x16, [x1]
               	str	x16, [x4]
               	add	x1, x1, #0x8
               	add	x6, x4, #0x8
               	ldr	x16, [x1]
               	str	x16, [x6]
               	add	x1, x4, #0x10
               	ldr	x16, [x2]
               	str	x16, [x1]
               	add	x1, x2, #0x8
               	add	x2, x4, #0x18
               	ldr	x16, [x1]
               	str	x16, [x2]
               	add	x1, x4, #0x20
               	ldr	x16, [x3]
               	str	x16, [x1]
               	add	x1, x3, #0x8
               	add	x2, x4, #0x28
               	ldr	x16, [x1]
               	str	x16, [x2]
               	add	x6, sp, #0x30
               	lsl	x2, x0, #3
               	add	x1, x4, x2
               	ldrsh	x7, [x1]
               	add	x3, x5, x2
               	ldrsh	x8, [x3]
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrsh	x7, [x1, #0x2]
               	ldrsh	x8, [x3, #0x2]
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrsh	x7, [x1, #0x4]
               	ldrsh	x3, [x3, #0x4]
               	cmp	w7, w3
               	b.ne	<addr>
               	ldrsh	x1, [x1, #0x6]
               	add	x2, x6, x2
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

<check_ext>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	mov	x0, #0x7f80             // =32640
               	mov	x1, #0x8081             // =32897
               	strh	w0, [sp, #0x30]
               	strh	w1, [sp, #0x40]
               	mov	x0, #0x1ff              // =511
               	mov	x1, #0x200              // =512
               	strh	w0, [sp, #0x32]
               	strh	w1, [sp, #0x42]
               	mov	x0, #0x5500             // =21760
               	mov	x1, #0x5601             // =22017
               	strh	w0, [sp, #0x34]
               	strh	w1, [sp, #0x44]
               	mov	x0, #0x12aa             // =4778
               	mov	x1, #0x13ab             // =5035
               	strh	w0, [sp, #0x36]
               	strh	w1, [sp, #0x46]
               	mov	x0, #0xfe34             // =65076
               	mov	x1, #0xff35             // =65333
               	strh	w0, [sp, #0x38]
               	strh	w1, [sp, #0x48]
               	mov	x0, #0x7e81             // =32385
               	mov	x1, #0x7f82             // =32642
               	strh	w0, [sp, #0x3a]
               	strh	w1, [sp, #0x4a]
               	mov	x0, #0xfd02             // =64770
               	mov	x1, #0xfe03             // =65027
               	strh	w0, [sp, #0x3c]
               	strh	w1, [sp, #0x4c]
               	mov	x0, #0xc040             // =49216
               	mov	x1, #0xc141             // =49473
               	strh	w0, [sp, #0x3e]
               	strh	w1, [sp, #0x4e]
               	ldr	q0, [sp, #0x30]
               	ldr	q1, [sp, #0x40]
               	fmov	d2, d0
               	fmov	d3, d1
               	fmov	d4, d0
               	fmov	d5, d1
               	ext	v0.16b, v0.16b, v1.16b, #0x5
               	mov	x2, sp
               	str	q0, [sp]
               	ext	v0.8b, v2.8b, v3.8b, #0x3
               	add	x7, sp, #0x10
               	str	d0, [sp, #0x10]
               	ext	v0.8b, v4.8b, v5.8b, #0x6
               	add	x8, sp, #0x18
               	str	d0, [sp, #0x18]
               	add	x0, sp, #0x20
               	add	x5, sp, #0x30
               	ldr	x16, [x5]
               	str	x16, [x0]
               	add	x9, sp, #0x28
               	add	x6, sp, #0x40
               	ldr	x16, [x6]
               	str	x16, [x9]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	add	x1, x0, #0x5
               	cmp	w1, #0x10
               	b.ge	<addr>
               	ldrb	w1, [x5, x1]
               	cmp	w3, w1
               	b.eq	<addr>
               	b	<addr>
               	sub	x1, x0, #0xb
               	ldrb	w1, [x6, x1]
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
               	ldrb	w1, [x5, x1]
               	cmp	w2, w1
               	b.eq	<addr>
               	b	<addr>
               	sub	x1, x0, #0x5
               	ldrb	w1, [x6, x1]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [sp, #0x26]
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
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	ext	v0.16b, v0.16b, v1.16b, #0x8
               	fmov	d1, d0
               	fmov	d2, #2.50000000
               	fcmp	d1, d2
               	mov	x0, #0x1                // =1
               	b.ne	<addr>
               	mov	d0, v0.d[1]
               	fmov	d1, #3.50000000
               	fcmp	d0, d1
               	cset	x0, ne
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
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
               	add	x1, sp, #0x50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	dup	v2.8b, v0.b[5]
               	add	x2, sp, #0x40
               	str	d2, [sp, #0x40]
               	dup	v2.8b, v1.b[13]
               	add	x3, sp, #0x48
               	str	d2, [sp, #0x48]
               	dup	v0.16b, v0.b[7]
               	mov	x4, sp
               	str	q0, [sp]
               	mov	x16, #-0x3f3f3f3f3f3f3f40 // =-4557430888798830400
               	dup	v0.2d, x16
               	add	x5, sp, #0x10
               	str	q0, [sp, #0x10]
               	dup	v0.4h, v1.h[6]
               	add	x6, sp, #0x58
               	str	d0, [sp, #0x58]
               	mov	x16, #0x12aa            // =4778
               	movk	x16, #0x12aa, lsl #16
               	movk	x16, #0x12aa, lsl #32
               	movk	x16, #0x12aa, lsl #48
               	dup	v0.2d, x16
               	add	x8, sp, #0x20
               	str	q0, [sp, #0x20]
               	adrp	x0, <addr>
               	ldr	d0, [x0, #0x40]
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
               	mov	x0, #0x7f80             // =32640
               	mov	x1, #0x700              // =1792
               	mov	x2, #0xc9c8             // =51656
               	strh	w0, [sp, #0x40]
               	strh	w1, [sp, #0x50]
               	strh	w2, [sp, #0x60]
               	mov	x0, #0x1ff              // =511
               	mov	x1, #0x150e             // =5390
               	mov	x2, #0xcbca             // =52170
               	strh	w0, [sp, #0x42]
               	strh	w1, [sp, #0x52]
               	strh	w2, [sp, #0x62]
               	mov	x0, #0x5500             // =21760
               	mov	x1, #0xc05              // =3077
               	mov	x2, #0xcdcc             // =52684
               	strh	w0, [sp, #0x44]
               	strh	w1, [sp, #0x54]
               	strh	w2, [sp, #0x64]
               	mov	x0, #0x12aa             // =4778
               	mov	x1, #0x313              // =787
               	mov	x2, #0xcfce             // =53198
               	strh	w0, [sp, #0x46]
               	strh	w1, [sp, #0x56]
               	strh	w2, [sp, #0x66]
               	mov	x0, #0xfe34             // =65076
               	mov	x1, #0x110a             // =4362
               	mov	x2, #0xd1d0             // =53712
               	strh	w0, [sp, #0x48]
               	strh	w1, [sp, #0x58]
               	strh	w2, [sp, #0x68]
               	mov	x0, #0x7e81             // =32385
               	mov	x1, #0x801              // =2049
               	mov	x2, #0xd3d2             // =54226
               	strh	w0, [sp, #0x4a]
               	strh	w1, [sp, #0x5a]
               	strh	w2, [sp, #0x6a]
               	mov	x0, #0xfd02             // =64770
               	mov	x1, #0x160f             // =5647
               	mov	x2, #0xd5d4             // =54740
               	strh	w0, [sp, #0x4c]
               	strh	w1, [sp, #0x5c]
               	strh	w2, [sp, #0x6c]
               	add	x9, sp, #0x40
               	mov	x0, #0xc040             // =49216
               	add	x2, sp, #0x50
               	mov	x1, #0xd06              // =3334
               	add	x8, sp, #0x60
               	mov	x3, #0xd7d6             // =55254
               	strh	w0, [sp, #0x4e]
               	strh	w1, [sp, #0x5e]
               	strh	w3, [sp, #0x6e]
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp, #0x50]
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
               	str	x20, [sp, #-0x60]!
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	mov	x0, #0x7e81             // =32385
               	mov	x1, #0x42c2             // =17090
               	strh	w0, [sp, #0x10]
               	strh	w1, [sp, #0x18]
               	mov	x0, #0x4fe              // =1278
               	mov	x1, #0xcf3              // =3315
               	strh	w0, [sp, #0x12]
               	strh	w1, [sp, #0x1a]
               	mov	x1, #0x1                // =1
               	mov	x2, #0x8778             // =34680
               	mov	x0, #0x0                // =0
               	strh	w1, [sp, #0x14]
               	strh	w2, [sp, #0x1c]
               	mov	x1, #0x37ff             // =14335
               	mov	x2, #0x6f8              // =1784
               	strh	w1, [sp, #0x16]
               	strh	w2, [sp, #0x1e]
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	zip1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x20]
               	zip2	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x28]
               	uzp1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x30]
               	uzp2	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x38]
               	trn1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x40]
               	trn2	v0.8b, v0.8b, v1.8b
               	str	d0, [sp, #0x48]
               	add	x2, sp, #0x10
               	add	x3, sp, #0x18
               	add	x9, sp, #0x20
               	add	x10, x9, #0x8
               	add	x11, x9, #0x10
               	add	x12, x9, #0x18
               	add	x13, x9, #0x20
               	add	x14, x9, #0x28
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldrsb	x5, [x3, x6]
               	cbz	x1, <addr>
               	add	x6, x6, #0x4
               	ldrsb	x6, [x3, x6]
               	cmp	w4, #0x8
               	b.ge	<addr>
               	ldrsb	x7, [x2, x4]
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.ge	<addr>
               	ldrsb	x4, [x2, x4]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldrsb	x8, [x3, x8]
               	cbz	x1, <addr>
               	ldrsb	x1, [x3, x0]
               	ldrsb	x15, [x9, x0]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldrsb	x5, [x10, x0]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsb	x5, [x11, x0]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrsb	x5, [x12, x0]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldrsb	x4, [x13, x0]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldrsb	x4, [x14, x0]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldrsb	x1, [x2, x1]
               	b	<addr>
               	ldrsb	x8, [x2, x0]
               	b	<addr>
               	sub	x4, x4, #0x8
               	ldrsb	x4, [x3, x4]
               	b	<addr>
               	sub	x7, x4, #0x8
               	ldrsb	x7, [x3, x7]
               	b	<addr>
               	add	x6, x6, #0x4
               	ldrsb	x6, [x2, x6]
               	b	<addr>
               	ldrsb	x5, [x2, x6]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x20, #0x0               // =0
               	bl	<addr>
               	orr	x20, x20, x0, lsl #1
               	mov	x0, #0x7e81             // =32385
               	mov	x1, #0x42c2             // =17090
               	strh	w0, [sp, #0x10]
               	strh	w1, [sp, #0x18]
               	mov	x0, #0x4fe              // =1278
               	mov	x1, #0xcf3              // =3315
               	strh	w0, [sp, #0x12]
               	strh	w1, [sp, #0x1a]
               	mov	x1, #0x1                // =1
               	mov	x2, #0x8778             // =34680
               	mov	x0, #0x0                // =0
               	strh	w1, [sp, #0x14]
               	strh	w2, [sp, #0x1c]
               	mov	x1, #0x37ff             // =14335
               	mov	x2, #0x6f8              // =1784
               	strh	w1, [sp, #0x16]
               	strh	w2, [sp, #0x1e]
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	zip1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x20]
               	zip2	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x28]
               	uzp1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x30]
               	uzp2	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x38]
               	trn1	v2.8b, v0.8b, v1.8b
               	str	d2, [sp, #0x40]
               	trn2	v0.8b, v0.8b, v1.8b
               	str	d0, [sp, #0x48]
               	add	x2, sp, #0x10
               	add	x3, sp, #0x18
               	add	x9, sp, #0x20
               	add	x10, x9, #0x8
               	add	x11, x9, #0x10
               	add	x12, x9, #0x18
               	add	x13, x9, #0x20
               	add	x14, x9, #0x28
               	lsr	x6, x0, #1
               	and	x1, x0, #0x1
               	lsl	x4, x0, #1
               	cbz	x1, <addr>
               	ldrb	w5, [x3, x6]
               	cbz	x1, <addr>
               	add	x6, x6, #0x4
               	ldrb	w6, [x3, x6]
               	cmp	w4, #0x8
               	b.ge	<addr>
               	ldrb	w7, [x2, x4]
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.ge	<addr>
               	ldrb	w4, [x2, x4]
               	cbz	x1, <addr>
               	sub	x8, x0, #0x1
               	ldrb	w8, [x3, x8]
               	cbz	x1, <addr>
               	ldrb	w1, [x3, x0]
               	ldrb	w15, [x9, x0]
               	cmp	w15, w5
               	b.ne	<addr>
               	ldrb	w5, [x10, x0]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrb	w5, [x11, x0]
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrb	w5, [x12, x0]
               	cmp	w5, w4
               	b.ne	<addr>
               	ldrb	w4, [x13, x0]
               	cmp	w4, w8
               	b.ne	<addr>
               	ldrb	w4, [x14, x0]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	add	x1, x0, #0x1
               	ldrb	w1, [x2, x1]
               	b	<addr>
               	ldrb	w8, [x2, x0]
               	b	<addr>
               	sub	x4, x4, #0x8
               	ldrb	w4, [x3, x4]
               	b	<addr>
               	sub	x7, x4, #0x8
               	ldrb	w7, [x3, x7]
               	b	<addr>
               	add	x6, x6, #0x4
               	ldrb	w6, [x2, x6]
               	b	<addr>
               	ldrb	w5, [x2, x6]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	orr	x20, x20, x0, lsl #2
               	bl	<addr>
               	orr	x20, x20, x0, lsl #3
               	bl	<addr>
               	orr	x20, x20, x0, lsl #4
               	bl	<addr>
               	orr	x20, x20, x0, lsl #5
               	bl	<addr>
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
               	orr	x20, x20, x0, lsl #14
               	bl	<addr>
               	orr	x20, x20, x0, lsl #15
               	bl	<addr>
               	orr	x20, x20, x0, lsl #16
               	bl	<addr>
               	orr	x0, x20, x0, lsl #17
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x20, [sp], #0x60
               	ret
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x20, #0x1               // =1
               	b	<addr>
