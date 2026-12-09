
vector_lane_runs_keep_what_they_do_not_write.aarch64:	file format elf64-littleaarch64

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

<partial>:
               	mov	v0.s[1], w0
               	mov	v0.s[3], w0
               	ret

<read_between>:
               	st1	{ v0.s }[2], [x1]
               	dup	v0.4s, w0
               	ret

<full>:
               	fmov	s0, w0
               	mov	v0.s[1], w1
               	mov	v0.s[2], w2
               	mov	v0.s[3], w3
               	ret

<bytes>:
               	ld1	{ v0.b }[0], [x0]
               	ldrb	w1, [x0, #0x1]
               	mov	v0.b[1], w1
               	ldrb	w1, [x0, #0x2]
               	mov	v0.b[2], w1
               	ldrb	w1, [x0, #0x3]
               	mov	v0.b[3], w1
               	ldrb	w1, [x0, #0x4]
               	mov	v0.b[4], w1
               	ldrb	w1, [x0, #0x5]
               	mov	v0.b[5], w1
               	ldrb	w1, [x0, #0x6]
               	mov	v0.b[6], w1
               	ldrb	w1, [x0, #0x7]
               	mov	v0.b[7], w1
               	ldrb	w1, [x0, #0x8]
               	mov	v0.b[8], w1
               	ldrb	w1, [x0, #0x9]
               	mov	v0.b[9], w1
               	ldrb	w1, [x0, #0xa]
               	mov	v0.b[10], w1
               	ldrb	w1, [x0, #0xb]
               	mov	v0.b[11], w1
               	ldrb	w1, [x0, #0xc]
               	mov	v0.b[12], w1
               	ldrb	w1, [x0, #0xd]
               	mov	v0.b[13], w1
               	ldrb	w1, [x0, #0xe]
               	mov	v0.b[14], w1
               	ldrb	w0, [x0, #0xf]
               	mov	v0.b[15], w0
               	ret

<dirty>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x200
               	mov	x0, #0x0                // =0
               	mov	x1, sp
               	add	x2, x1, x0, lsl #3
               	mov	x3, #-0x1               // =-1
               	str	x3, [x2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	add	sp, sp, #0x200
               	ldp	x29, x30, [sp], #0x10
               	ret

<pointer_member>:
               	mov	x0, #0x0                // =0
               	ret

<put2>:
               	str	w1, [x0]
               	str	w2, [x0, #0x4]
               	ret

<put3>:
               	mov	w1, w1
               	str	x1, [x0]
               	str	wzr, [x0, #0x8]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	mov	x0, #0x7                // =7
               	str	w0, [sp, #0x48]
               	mov	x7, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldrsw	x0, [sp, #0x48]
               	ldr	q0, [x7]
               	bl	<addr>
               	smov	x0, v0.s[0]
               	cmp	x0, #0xa
               	b.ne	<addr>
               	smov	x0, v0.s[1]
               	cmp	x0, #0x7
               	b.ne	<addr>
               	smov	x0, v0.s[2]
               	cmp	x0, #0x1e
               	b.ne	<addr>
               	smov	x0, v0.s[3]
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [sp, #0x18]
               	mov	x7, sp
               	ldrsw	x0, [sp, #0x48]
               	ldr	q0, [x7]
               	add	x1, sp, #0x18
               	bl	<addr>
               	ldrsw	x0, [sp, #0x18]
               	cmp	w0, #0x1e
               	b.ne	<addr>
               	smov	x0, v0.s[0]
               	cmp	x0, #0x7
               	b.ne	<addr>
               	smov	x0, v0.s[1]
               	cmp	x0, #0x7
               	b.ne	<addr>
               	smov	x0, v0.s[2]
               	cmp	x0, #0x7
               	b.ne	<addr>
               	smov	x0, v0.s[3]
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x48]
               	ldrsw	x1, [sp, #0x48]
               	add	x1, x1, #0x1
               	ldrsw	x2, [sp, #0x48]
               	add	x2, x2, #0x2
               	ldrsw	x3, [sp, #0x48]
               	add	x3, x3, #0x3
               	bl	<addr>
               	smov	x0, v0.s[0]
               	cmp	x0, #0x7
               	b.ne	<addr>
               	smov	x0, v0.s[1]
               	cmp	x0, #0x8
               	b.ne	<addr>
               	smov	x0, v0.s[2]
               	cmp	x0, #0x9
               	b.ne	<addr>
               	smov	x0, v0.s[3]
               	cmp	x0, #0xa
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0xd                // =13
               	add	x2, sp, #0x28
               	ldrsw	x3, [sp, #0x48]
               	madd	x3, x0, x1, x3
               	and	x3, x3, #0xff
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x0, sp, #0x28
               	bl	<addr>
               	umov	w0, v0.b[0]
               	ldrb	w1, [sp, #0x28]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v0.b[1]
               	ldrb	w1, [sp, #0x29]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	ldrb	w1, [sp, #0x2a]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[3]
               	ldrb	w1, [sp, #0x2b]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[4]
               	ldrb	w1, [sp, #0x2c]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[5]
               	ldrb	w1, [sp, #0x2d]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[6]
               	ldrb	w1, [sp, #0x2e]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[7]
               	ldrb	w1, [sp, #0x2f]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[8]
               	ldrb	w1, [sp, #0x30]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[9]
               	ldrb	w1, [sp, #0x31]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[10]
               	ldrb	w1, [sp, #0x32]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[11]
               	ldrb	w1, [sp, #0x33]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[12]
               	ldrb	w1, [sp, #0x34]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[13]
               	ldrb	w1, [sp, #0x35]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[14]
               	ldrb	w1, [sp, #0x36]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[15]
               	ldrb	w1, [sp, #0x37]
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x0, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldrsw	x1, [sp, #0x48]
               	ldrsw	x2, [sp, #0x48]
               	neg	x2, x2
               	bl	<addr>
               	ldrsw	x0, [sp, #0x20]
               	cmp	w0, #0x7
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x24]
               	cmn	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	w16, [x1, #0x8]
               	str	w16, [x0, #0x8]
               	ldrsw	x1, [sp, #0x48]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x38]
               	cmp	w0, #0x7
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x3c]
               	cbnz	w0, <addr>
               	ldrsw	x0, [sp, #0x40]
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
