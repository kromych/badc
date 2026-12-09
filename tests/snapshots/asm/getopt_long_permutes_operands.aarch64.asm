
getopt_long_permutes_operands.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1a0
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	ldrb	w16, [x1, #0x4]
               	strb	w16, [x0, #0x4]
               	add	x1, sp, #0x8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	w16, [x2]
               	str	w16, [x1]
               	add	x2, sp, #0x10
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	w16, [x3]
               	str	w16, [x2]
               	add	x3, sp, #0x18
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	w16, [x4]
               	str	w16, [x3]
               	ldrb	w16, [x4, #0x4]
               	strb	w16, [x3, #0x4]
               	add	x4, sp, #0x20
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	w16, [x5]
               	str	w16, [x4]
               	ldrb	w16, [x5, #0x4]
               	strb	w16, [x4, #0x4]
               	add	x5, sp, #0x28
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	w16, [x6]
               	str	w16, [x5]
               	add	x6, sp, #0xb8
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	x16, [x7]
               	str	x16, [x6]
               	ldrh	w16, [x7, #0x8]
               	strh	w16, [x6, #0x8]
               	add	x7, sp, #0x30
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	ldr	w16, [x8]
               	str	w16, [x7]
               	ldrh	w16, [x8, #0x4]
               	strh	w16, [x7, #0x4]
               	ldrb	w16, [x8, #0x6]
               	strb	w16, [x7, #0x6]
               	add	x8, sp, #0x38
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	w16, [x9]
               	str	w16, [x8]
               	ldrh	w16, [x9, #0x4]
               	strh	w16, [x8, #0x4]
               	ldrb	w16, [x9, #0x6]
               	strb	w16, [x8, #0x6]
               	add	x9, sp, #0x40
               	adrp	x10, <page>
               	add	x10, x10, <lo12>
               	ldrh	w16, [x10]
               	strh	w16, [x9]
               	ldrb	w16, [x10, #0x2]
               	strb	w16, [x9, #0x2]
               	add	x10, sp, #0x48
               	adrp	x11, <page>
               	add	x11, x11, <lo12>
               	ldrh	w16, [x11]
               	strh	w16, [x10]
               	ldrb	w16, [x11, #0x2]
               	strb	w16, [x10, #0x2]
               	str	x0, [sp, #0x140]
               	str	x1, [sp, #0x148]
               	str	x2, [sp, #0x150]
               	str	x3, [sp, #0x158]
               	str	x4, [sp, #0x160]
               	str	x5, [sp, #0x168]
               	str	x6, [sp, #0x170]
               	str	x7, [sp, #0x178]
               	str	x8, [sp, #0x180]
               	str	x9, [sp, #0x188]
               	str	x10, [sp, #0x190]
               	str	xzr, [sp, #0x198]
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	ldrb	w16, [x1, #0x4]
               	strb	w16, [x0, #0x4]
               	add	x1, sp, #0x58
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrh	w16, [x2]
               	strh	w16, [x1]
               	ldrb	w16, [x2, #0x2]
               	strb	w16, [x1, #0x2]
               	add	x2, sp, #0x60
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldrh	w16, [x3]
               	strh	w16, [x2]
               	ldrb	w16, [x3, #0x2]
               	strb	w16, [x2, #0x2]
               	str	x0, [sp, #0xc8]
               	str	x1, [sp, #0xd0]
               	str	x2, [sp, #0xd8]
               	str	xzr, [sp, #0xe0]
               	add	x0, sp, #0x68
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	ldrb	w16, [x1, #0x4]
               	strb	w16, [x0, #0x4]
               	add	x1, sp, #0x70
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	w16, [x2]
               	str	w16, [x1]
               	ldrh	w16, [x2, #0x4]
               	strh	w16, [x1, #0x4]
               	ldrb	w16, [x2, #0x6]
               	strb	w16, [x1, #0x6]
               	add	x2, sp, #0x78
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x16, [x3]
               	str	x16, [x2]
               	add	x3, sp, #0x80
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldrh	w16, [x4]
               	strh	w16, [x3]
               	ldrb	w16, [x4, #0x2]
               	strb	w16, [x3, #0x2]
               	str	x0, [sp, #0xe8]
               	str	x1, [sp, #0xf0]
               	str	x2, [sp, #0xf8]
               	str	x3, [sp, #0x100]
               	str	xzr, [sp, #0x108]
               	add	x0, sp, #0x88
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	ldrb	w16, [x1, #0x4]
               	strb	w16, [x0, #0x4]
               	add	x1, sp, #0x90
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrh	w16, [x2]
               	strh	w16, [x1]
               	ldrb	w16, [x2, #0x2]
               	strb	w16, [x1, #0x2]
               	add	x2, sp, #0x98
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	w16, [x3]
               	str	w16, [x2]
               	add	x3, sp, #0xa0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldrh	w16, [x4]
               	strh	w16, [x3]
               	ldrb	w16, [x4, #0x2]
               	strb	w16, [x3, #0x2]
               	add	x4, sp, #0xa8
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldrh	w16, [x5]
               	strh	w16, [x4]
               	ldrb	w16, [x5, #0x2]
               	strb	w16, [x4, #0x2]
               	str	x0, [sp, #0x110]
               	str	x1, [sp, #0x118]
               	str	x2, [sp, #0x120]
               	str	x3, [sp, #0x128]
               	str	x4, [sp, #0x130]
               	str	xzr, [sp, #0x138]
               	mov	x0, #-0x1               // =-1
               	str	w0, [sp, #0xb0]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	str	wzr, [x0]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	str	wzr, [x0]
               	mov	x0, #0xb                // =11
               	add	x1, sp, #0x140
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x61
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	x1, sp, #0x140
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x62
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	x1, sp, #0x140
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x42
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrsw	x0, [sp, #0xb0]
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	x1, sp, #0x140
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x47
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrsw	x0, [sp, #0xb0]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	x1, sp, #0x140
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x63
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	x1, sp, #0x140
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x7
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0xb0]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	x1, sp, #0x140
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmn	x0, #0x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x0, [x0]
               	cmp	w0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x180]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x188]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x190]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x4, #0x0                // =0
               	str	w4, [x0]
               	mov	x0, #0x3                // =3
               	add	x1, sp, #0xc8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x3f
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x0, [x0]
               	cmp	w0, #0x78
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	x1, sp, #0xc8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x4, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x3a
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x0, [x0]
               	cmp	w0, #0x62
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x3
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [x0]
               	mov	x0, #0x4                // =4
               	add	x1, sp, #0xe8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x41
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0xb0]
               	cbz	w0, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	x1, sp, #0xe8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x42
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	x1, sp, #0xe8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x61
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	x1, sp, #0xe8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, sp, #0xb0
               	bl	<addr>
               	sxtw	x0, w0
               	cmn	x0, #0x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x1                // =1
               	str	w1, [x0]
               	mov	x0, #0x5                // =5
               	add	x1, sp, #0x110
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x61
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	x1, sp, #0x110
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x62
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	x1, sp, #0x110
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x61
               	b.ne	<addr>
               	mov	x0, #0x5                // =5
               	add	x1, sp, #0x110
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cmn	x0, #0x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x0, [x0]
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
