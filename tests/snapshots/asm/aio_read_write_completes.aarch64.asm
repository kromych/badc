
aio_read_write_completes.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x310
               	stp	x20, x21, [sp]
               	str	x22, [sp, #0x10]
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
               	cmp	w22, #0x0
               	b.ge	<addr>
               	mov	x0, #0x2                // =2
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x58
               	bl	<addr>
               	str	xzr, [sp, #0x118]
               	str	xzr, [sp, #0x120]
               	str	xzr, [sp, #0x128]
               	str	xzr, [sp, #0x130]
               	str	xzr, [sp, #0x138]
               	str	xzr, [sp, #0x140]
               	str	xzr, [sp, #0x148]
               	str	xzr, [sp, #0x150]
               	str	xzr, [sp, #0x158]
               	str	xzr, [sp, #0x160]
               	str	xzr, [sp, #0x168]
               	str	xzr, [sp, #0x170]
               	str	xzr, [sp, #0x178]
               	str	xzr, [sp, #0x180]
               	str	xzr, [sp, #0x188]
               	str	xzr, [sp, #0x190]
               	str	xzr, [sp, #0x198]
               	str	xzr, [sp, #0x1a0]
               	str	xzr, [sp, #0x1a8]
               	str	xzr, [sp, #0x1b0]
               	str	xzr, [sp, #0x1b8]
               	str	w22, [sp, #0x118]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x128]
               	mov	x0, #0xc                // =12
               	str	x0, [sp, #0x130]
               	str	xzr, [sp, #0x198]
               	mov	x21, #0x1               // =1
               	str	w21, [sp, #0x144]
               	add	x0, sp, #0x118
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x20, sp, #0x118
               	add	x0, sp, #0x48
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	str	x20, [sp, #0x30]
               	b	<addr>
               	mov	x1, x21
               	add	x0, sp, #0x30
               	add	x2, sp, #0x48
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
               	cmp	x0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	xzr, [sp, #0x1c0]
               	str	xzr, [sp, #0x1c8]
               	str	xzr, [sp, #0x1d0]
               	str	xzr, [sp, #0x1d8]
               	str	xzr, [sp, #0x1e0]
               	str	xzr, [sp, #0x1e8]
               	str	xzr, [sp, #0x1f0]
               	str	xzr, [sp, #0x1f8]
               	str	xzr, [sp, #0x200]
               	str	xzr, [sp, #0x208]
               	str	xzr, [sp, #0x210]
               	str	xzr, [sp, #0x218]
               	str	xzr, [sp, #0x220]
               	str	xzr, [sp, #0x228]
               	str	xzr, [sp, #0x230]
               	str	xzr, [sp, #0x238]
               	str	xzr, [sp, #0x240]
               	str	xzr, [sp, #0x248]
               	str	xzr, [sp, #0x250]
               	str	xzr, [sp, #0x258]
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
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x20, sp, #0x1c0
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
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x268
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x268]
               	str	x0, [sp, #0x270]
               	str	x0, [sp, #0x278]
               	str	x0, [sp, #0x280]
               	str	x0, [sp, #0x288]
               	str	x0, [sp, #0x290]
               	str	x0, [sp, #0x298]
               	str	x0, [sp, #0x2a0]
               	str	x0, [sp, #0x2a8]
               	str	x0, [sp, #0x2b0]
               	str	x0, [sp, #0x2b8]
               	str	x0, [sp, #0x2c0]
               	str	x0, [sp, #0x2c8]
               	str	x0, [sp, #0x2d0]
               	str	x0, [sp, #0x2d8]
               	str	x0, [sp, #0x2e0]
               	str	x0, [sp, #0x2e8]
               	str	x0, [sp, #0x2f0]
               	str	x0, [sp, #0x2f8]
               	str	x0, [sp, #0x300]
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
               	str	x0, [sp, #0x70]
               	str	x0, [sp, #0x78]
               	str	x0, [sp, #0x80]
               	str	x0, [sp, #0x88]
               	str	x0, [sp, #0x90]
               	str	x0, [sp, #0x98]
               	str	x0, [sp, #0xa0]
               	str	x0, [sp, #0xa8]
               	str	x0, [sp, #0xb0]
               	str	x0, [sp, #0xb8]
               	str	x0, [sp, #0xc0]
               	str	x0, [sp, #0xc8]
               	str	x0, [sp, #0xd0]
               	str	x0, [sp, #0xd8]
               	str	x0, [sp, #0xe0]
               	str	x0, [sp, #0xe8]
               	str	x0, [sp, #0xf0]
               	str	x0, [sp, #0xf8]
               	str	x0, [sp, #0x100]
               	str	x0, [sp, #0x108]
               	str	x0, [sp, #0x110]
               	str	w22, [sp, #0x70]
               	mov	x2, #0x2                // =2
               	str	w2, [sp, #0x74]
               	str	x1, [sp, #0x38]
               	str	x3, [sp, #0x40]
               	mov	x3, x0
               	add	x1, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	ldr	x22, [sp, #0x10]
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
               	ldr	x22, [sp, #0x10]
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
               	ldr	x22, [sp, #0x10]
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
               	ldr	x22, [sp, #0x10]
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
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x70
               	bl	<addr>
               	mov	x0, x22
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x310
               	ldp	x29, x30, [sp], #0x10
               	ret
