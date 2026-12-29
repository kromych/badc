
aio_read_write_completes.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x310
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	add	x0, sp, #0x58
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	w16, [x1, #0x10]
               	str	w16, [x0, #0x10]
               	ldrb	w16, [x1, #0x14]
               	strb	w16, [x0, #0x14]
               	bl	<addr>
               	mov	x22, x0
               	tbz	w22, #0x1f, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x58
               	bl	<addr>
               	stp	xzr, xzr, [sp, #0x118]
               	stp	xzr, xzr, [sp, #0x128]
               	stp	xzr, xzr, [sp, #0x138]
               	stp	xzr, xzr, [sp, #0x148]
               	stp	xzr, xzr, [sp, #0x158]
               	stp	xzr, xzr, [sp, #0x168]
               	stp	xzr, xzr, [sp, #0x178]
               	stp	xzr, xzr, [sp, #0x188]
               	stp	xzr, xzr, [sp, #0x198]
               	stp	xzr, xzr, [sp, #0x1a8]
               	str	xzr, [sp, #0x1b8]
               	str	w22, [sp, #0x118]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x128]
               	mov	x0, #0xc                // =12
               	str	x0, [sp, #0x130]
               	str	xzr, [sp, #0x198]
               	mov	x20, #0x1               // =1
               	str	w20, [sp, #0x144]
               	add	x0, sp, #0x118
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x21, sp, #0x118
               	add	x23, sp, #0x48
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x23]
               	str	x21, [sp, #0x30]
               	b	<addr>
               	mov	x1, x20
               	mov	x2, x23
               	add	x0, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	mov	x0, x21
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x73
               	b.eq	<addr>
               	cbnz	w0, <addr>
               	mov	x0, x21
               	bl	<addr>
               	cmp	x0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	stp	xzr, xzr, [sp, #0x1c0]
               	stp	xzr, xzr, [sp, #0x1d0]
               	stp	xzr, xzr, [sp, #0x1e0]
               	stp	xzr, xzr, [sp, #0x1f0]
               	stp	xzr, xzr, [x29, #-0x110]
               	stp	xzr, xzr, [x29, #-0x100]
               	stp	xzr, xzr, [x29, #-0xf0]
               	stp	xzr, xzr, [x29, #-0xe0]
               	stp	xzr, xzr, [x29, #-0xd0]
               	stp	xzr, xzr, [x29, #-0xc0]
               	str	xzr, [sp, #0x260]
               	str	w22, [sp, #0x1c0]
               	add	x0, sp, #0x20
               	str	x0, [sp, #0x1d0]
               	mov	x0, #0x8                // =8
               	str	x0, [sp, #0x1d8]
               	str	xzr, [sp, #0x240]
               	add	x0, sp, #0x1c0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x21, sp, #0x1c0
               	add	x23, sp, #0x48
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x23]
               	str	x21, [sp, #0x30]
               	b	<addr>
               	mov	x1, x20
               	mov	x2, x23
               	add	x0, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	mov	x0, x21
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x73
               	b.eq	<addr>
               	cbnz	w0, <addr>
               	mov	x0, x21
               	bl	<addr>
               	cmp	x0, #0x8
               	b.ne	<addr>
               	add	x0, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x6                // =6
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x268
               	mov	x0, #0x0                // =0
               	stp	x0, x0, [x29, #-0xa8]
               	stp	x0, x0, [x29, #-0x98]
               	stp	x0, x0, [x29, #-0x88]
               	stp	x0, x0, [x29, #-0x78]
               	stp	x0, x0, [x29, #-0x68]
               	stp	x0, x0, [x29, #-0x58]
               	stp	x0, x0, [x29, #-0x48]
               	stp	x0, x0, [x29, #-0x38]
               	stp	x0, x0, [x29, #-0x28]
               	stp	x0, x0, [x29, #-0x18]
               	str	x0, [sp, #0x308]
               	str	w22, [sp, #0x268]
               	add	x2, sp, #0x28
               	str	x2, [sp, #0x278]
               	mov	x2, #0x4                // =4
               	str	x2, [sp, #0x280]
               	mov	x2, #0x8                // =8
               	str	x2, [sp, #0x2e8]
               	str	w0, [sp, #0x26c]
               	add	x3, sp, #0x70
               	stp	x0, x0, [sp, #0x70]
               	stp	x0, x0, [sp, #0x80]
               	stp	x0, x0, [sp, #0x90]
               	stp	x0, x0, [sp, #0xa0]
               	stp	x0, x0, [sp, #0xb0]
               	stp	x0, x0, [sp, #0xc0]
               	stp	x0, x0, [sp, #0xd0]
               	stp	x0, x0, [sp, #0xe0]
               	stp	x0, x0, [sp, #0xf0]
               	stp	x0, x0, [sp, #0x100]
               	str	x0, [sp, #0x110]
               	mov	x2, #0x2                // =2
               	stp	w22, w2, [sp, #0x70]
               	stp	x1, x3, [sp, #0x38]
               	mov	x3, x0
               	add	x1, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x268
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x268
               	bl	<addr>
               	cmp	x0, #0x4
               	b.ne	<addr>
               	add	x0, sp, #0x28
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1000             // =4096
               	movk	x0, #0x10, lsl #16
               	add	x1, sp, #0x118
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x20, sp, #0x118
               	add	x21, sp, #0x48
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x21]
               	str	x20, [sp, #0x30]
               	b	<addr>
               	mov	x2, x21
               	add	x0, sp, #0x30
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x73
               	b.eq	<addr>
               	cbnz	w0, <addr>
               	mov	x0, x20
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x22
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x2
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x70
               	bl	<addr>
               	mov	x0, x22
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
