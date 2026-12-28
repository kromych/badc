
arm_neon_aegis_round.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x60
               	mov	x1, sp
               	mov	x0, #0x1c05             // =7173
               	strh	w0, [sp]
               	mov	x0, #0x4a33             // =18995
               	strh	w0, [sp, #0x2]
               	mov	x0, #0x7861             // =30817
               	strh	w0, [sp, #0x4]
               	mov	x0, #0xa68f             // =42639
               	strh	w0, [sp, #0x6]
               	mov	x0, #0xd4bd             // =54461
               	strh	w0, [sp, #0x8]
               	mov	x0, #0x2eb              // =747
               	strh	w0, [sp, #0xa]
               	mov	x0, #0x3019             // =12313
               	strh	w0, [sp, #0xc]
               	mov	x0, #0x5e47             // =24135
               	strh	w0, [sp, #0xe]
               	ldr	q0, [sp]
               	rev32	v0.8h, v0.8h
               	add	x2, sp, #0x30
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	and	x4, x0, #0xc
               	add	x5, x0, #0x2
               	and	x5, x5, #0x3
               	orr	x4, x4, x5
               	ldrb	w4, [x1, x4]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp]
               	umov	w0, v0.b[5]
               	eor	x0, x0, #0xff
               	mov	v1.16b, v0.16b
               	mov	v1.b[5], w0
               	add	x2, sp, #0x20
               	cmeq	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x20]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrb	w3, [x2, x0]
               	cmp	w0, #0x5
               	mov	x17, #0xff              // =255
               	csel	x4, x1, x17, eq
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0xc5c8             // =50632
               	strh	w0, [sp, #0x10]
               	mov	x0, #0xbfc2             // =49090
               	strh	w0, [sp, #0x12]
               	mov	x0, #0xb9bc             // =47548
               	strh	w0, [sp, #0x14]
               	mov	x0, #0xb3b6             // =46006
               	strh	w0, [sp, #0x16]
               	mov	x0, #0xadb0             // =44464
               	strh	w0, [sp, #0x18]
               	mov	x0, #0xa7aa             // =42922
               	strh	w0, [sp, #0x1a]
               	mov	x0, #0xa1a4             // =41380
               	strh	w0, [sp, #0x1c]
               	mov	x0, #0x9b9e             // =39838
               	strh	w0, [sp, #0x1e]
               	add	x3, sp, #0x30
               	mov	x6, sp
               	ldr	q0, [sp]
               	add	x7, sp, #0x10
               	ldr	q1, [sp, #0x10]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldr	q2, [x2]
               	tbx	v0.16b, { v1.16b }, v2.16b
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w1, [x2, x0]
               	cmp	w1, #0x10
               	b.ge	<addr>
               	ldrb	w1, [x7, x1]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	ldrb	w1, [x6, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x1, #0x7f               // =127
               	mov	x0, #0x0                // =0
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	ldrb	w2, [x3, x0]
               	sxtb	x2, w2
               	cmp	w2, w1
               	csel	x1, x2, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	cmn	w1, #0x80
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x7788            // =30600
               	movk	x16, #0x5566, lsl #16
               	movk	x16, #0x3344, lsl #32
               	movk	x16, #0x1122, lsl #48
               	fmov	d0, x16
               	mov	x16, #0xff00            // =65280
               	movk	x16, #0xddee, lsl #16
               	movk	x16, #0xbbcc, lsl #32
               	movk	x16, #0x99aa, lsl #48
               	fmov	d1, x16
               	mov	v0.d[1], v1.d[0]
               	mov	x0, v0.d[0]
               	mov	x17, #0x7788            // =30600
               	movk	x17, #0x5566, lsl #16
               	movk	x17, #0x3344, lsl #32
               	movk	x17, #0x1122, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, v0.d[1]
               	mov	x17, #0xff00            // =65280
               	movk	x17, #0xddee, lsl #16
               	movk	x17, #0xbbcc, lsl #32
               	movk	x17, #0x99aa, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, sp
               	ldr	q1, [sp]
               	shl	v2.16b, v1.16b, #0x1
               	sshr	v0.16b, v1.16b, #0x7
               	mov	x0, #0x1b               // =27
               	smov	x1, v0.b[0]
               	and	x1, x1, x0
               	mov	v3.b[0], w1
               	smov	x1, v0.b[1]
               	and	x1, x1, x0
               	mov	v3.b[1], w1
               	smov	x1, v0.b[2]
               	and	x1, x1, x0
               	mov	v3.b[2], w1
               	smov	x1, v0.b[3]
               	and	x1, x1, x0
               	mov	v3.b[3], w1
               	smov	x1, v0.b[4]
               	and	x1, x1, x0
               	mov	v3.b[4], w1
               	smov	x1, v0.b[5]
               	and	x1, x1, x0
               	mov	v3.b[5], w1
               	smov	x1, v0.b[6]
               	and	x1, x1, x0
               	mov	v3.b[6], w1
               	smov	x1, v0.b[7]
               	and	x1, x1, x0
               	mov	v3.b[7], w1
               	smov	x1, v0.b[8]
               	and	x1, x1, x0
               	mov	v3.b[8], w1
               	smov	x1, v0.b[9]
               	and	x1, x1, x0
               	mov	v3.b[9], w1
               	smov	x1, v0.b[10]
               	and	x1, x1, x0
               	mov	v3.b[10], w1
               	smov	x1, v0.b[11]
               	and	x1, x1, x0
               	mov	v3.b[11], w1
               	smov	x1, v0.b[12]
               	and	x1, x1, x0
               	mov	v3.b[12], w1
               	smov	x1, v0.b[13]
               	and	x1, x1, x0
               	mov	v3.b[13], w1
               	smov	x1, v0.b[14]
               	and	x1, x1, x0
               	mov	v3.b[14], w1
               	smov	x1, v0.b[15]
               	and	x1, x1, x0
               	mov	v0.16b, v3.16b
               	mov	v0.b[15], w1
               	eor	v0.16b, v2.16b, v0.16b
               	rev32	v2.8h, v1.8h
               	eor	v0.16b, v0.16b, v2.16b
               	eor	v1.16b, v1.16b, v0.16b
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	q2, [x1]
               	tbl	v1.16b, { v1.16b }, v2.16b
               	eor	v0.16b, v0.16b, v1.16b
               	mov	x5, #0x0                // =0
               	add	x8, sp, #0x50
               	mov	x1, x5
               	and	x3, x1, #0xc
               	and	x4, x1, #0x3
               	add	x6, x3, x4
               	ldrb	w6, [x2, x6]
               	tst	x6, #0x80
               	csel	x7, x0, x5, ne
               	eor	x6, x7, x6, lsl #1
               	and	x9, x6, #0xff
               	add	x6, x4, #0x1
               	and	x6, x6, #0x3
               	add	x6, x3, x6
               	ldrb	w7, [x2, x6]
               	tst	x7, #0x80
               	csel	x10, x0, x5, ne
               	eor	x7, x10, x7, lsl #1
               	and	x7, x7, #0xff
               	eor	x7, x9, x7
               	ldrb	w6, [x2, x6]
               	eor	x6, x7, x6
               	add	x7, x4, #0x2
               	and	x7, x7, #0x3
               	add	x7, x3, x7
               	ldrb	w7, [x2, x7]
               	eor	x6, x6, x7
               	add	x4, x4, #0x3
               	and	x4, x4, #0x3
               	add	x3, x3, x4
               	ldrb	w3, [x2, x3]
               	eor	x3, x6, x3
               	strb	w3, [x8, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	umov	w0, v0.b[0]
               	ldrb	w1, [sp, #0x50]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v0.b[1]
               	ldrb	w1, [sp, #0x51]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	ldrb	w1, [sp, #0x52]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[3]
               	ldrb	w1, [sp, #0x53]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[4]
               	ldrb	w1, [sp, #0x54]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[5]
               	ldrb	w1, [sp, #0x55]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[6]
               	ldrb	w1, [sp, #0x56]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[7]
               	ldrb	w1, [sp, #0x57]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[8]
               	ldrb	w1, [sp, #0x58]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[9]
               	ldrb	w1, [sp, #0x59]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[10]
               	ldrb	w1, [sp, #0x5a]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[11]
               	ldrb	w1, [sp, #0x5b]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[12]
               	ldrb	w1, [sp, #0x5c]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[13]
               	ldrb	w1, [sp, #0x5d]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[14]
               	ldrb	w1, [sp, #0x5e]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[15]
               	ldrb	w1, [sp, #0x5f]
               	cmp	x0, x1
               	b.ne	<addr>
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
