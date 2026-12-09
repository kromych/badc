
socket_type_peek_and_pktinfo.aarch64:	file format elf64-littleaarch64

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
               	str	x20, [sp, #-0xd0]!
               	stp	x29, x30, [sp, #0xc0]
               	add	x29, sp, #0xc0
               	mov	x2, #0x0                // =0
               	str	w2, [sp, #0x28]
               	mov	x0, #0x4                // =4
               	str	w0, [sp, #0x30]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x2                // =2
               	add	x3, sp, #0x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	ldrsw	x0, [sp, #0x20]
               	mov	x1, #0x1                // =1
               	mov	x2, #0x3                // =3
               	add	x3, sp, #0x28
               	add	x4, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrsw	x0, [sp, #0x28]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	ldrsw	x0, [sp, #0x20]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x24]
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	mov	x1, #0x1                // =1
               	mov	x2, #0x0                // =0
               	add	x3, sp, #0x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	ldrsw	x0, [sp, #0x24]
               	mov	x1, #0x1                // =1
               	mov	x2, #0x3                // =3
               	add	x3, sp, #0x28
               	add	x4, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrsw	x0, [sp, #0x28]
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	ldrsw	x0, [sp, #0x20]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x2                // =2
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	cmp	x0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	ldrsw	x0, [sp, #0x24]
               	add	x1, sp, #0x38
               	mov	x2, #0x1                // =1
               	mov	x3, #0x2                // =2
               	bl	<addr>
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x38]
               	cmp	w0, #0x61
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	ldrsw	x0, [sp, #0x24]
               	add	x1, sp, #0x38
               	mov	x2, #0x2                // =2
               	mov	x3, #0x100              // =256
               	bl	<addr>
               	cmp	x0, #0x2
               	b.ne	<addr>
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	ldrsw	x0, [sp, #0x20]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x24]
               	bl	<addr>
               	mov	x0, #0x10               // =16
               	str	w0, [sp, #0x40]
               	mov	x0, #0x70               // =112
               	strb	w0, [sp, #0x48]
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x50]
               	mov	x0, #0x2                // =2
               	mov	x1, #0x2                // =2
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, #0x2                // =2
               	str	xzr, [sp, #0x60]
               	str	x0, [sp, #0x58]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x7f00, lsl #16
               	bl	<addr>
               	str	w0, [sp, #0x5c]
               	cmp	w20, #0x0
               	b.lt	<addr>
               	mov	x0, x20
               	add	x1, sp, #0x58
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x15               // =21
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x20, [sp], #0xd0
               	ret
               	mov	x0, x20
               	add	x1, sp, #0x58
               	add	x2, sp, #0x40
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x16               // =22
               	b	<addr>
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x8                // =8
               	add	x3, sp, #0x50
               	mov	x4, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x17               // =23
               	b	<addr>
               	mov	x0, x20
               	add	x1, sp, #0x48
               	mov	x2, #0x1                // =1
               	mov	x3, #0x0                // =0
               	add	x4, sp, #0x58
               	mov	x5, #0x10               // =16
               	bl	<addr>
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x18               // =24
               	b	<addr>
               	add	x1, sp, #0x68
               	add	x0, sp, #0x48
               	str	x0, [sp, #0x68]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x70]
               	mov	x2, #0x0                // =0
               	str	x2, [sp, #0x88]
               	str	x2, [sp, #0x90]
               	str	x2, [sp, #0xb8]
               	str	x1, [sp, #0x98]
               	str	x0, [sp, #0xa0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0xa8]
               	mov	x0, #0x28               // =40
               	str	x0, [sp, #0xb0]
               	mov	x0, x20
               	add	x1, sp, #0x88
               	bl	<addr>
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x19               // =25
               	b	<addr>
               	ldr	x0, [sp, #0xb0]
               	cmp	x0, #0x10
               	b.lo	<addr>
               	ldr	x1, [sp, #0xa8]
               	mov	x2, #0x0                // =0
               	str	x20, [sp, #0x10]
               	b	<addr>
               	str	x2, [sp, #0x18]
               	add	x0, sp, #0x88
               	bl	<addr>
               	mov	x1, x0
               	ldr	x2, [sp, #0x18]
               	cbz	x1, <addr>
               	ldrsw	x0, [x1, #0x8]
               	cbnz	w0, <addr>
               	ldrsw	x0, [x1, #0xc]
               	cmp	w0, #0x8
               	b.ne	<addr>
               	add	x0, sp, #0x78
               	add	x2, x1, #0x10
               	ldr	x16, [x2]
               	str	x16, [x0]
               	ldr	w16, [x2, #0x8]
               	str	w16, [x0, #0x8]
               	ldr	w20, [x1, #0x18]
               	str	x1, [sp, #0x18]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x7f00, lsl #16
               	bl	<addr>
               	mov	w0, w0
               	ldr	x1, [sp, #0x18]
               	cmp	x20, x0
               	mov	x2, #0x0                // =0
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x78]
               	cmp	w0, #0x0
               	cset	x2, gt
               	b	<addr>
               	ldr	x20, [sp, #0x10]
               	str	x2, [sp, #0x18]
               	mov	x0, x20
               	bl	<addr>
               	ldr	x2, [sp, #0x18]
               	cbnz	w2, <addr>
               	mov	x0, #0x1a               // =26
               	b	<addr>
               	mov	x0, #0xa                // =10
               	mov	x1, #0x2                // =2
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmp	w20, #0x0
               	b.lt	<addr>
               	mov	x0, x20
               	mov	x1, #0x29               // =41
               	mov	x2, #0x31               // =49
               	add	x3, sp, #0x50
               	mov	x4, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1b               // =27
               	b	<addr>
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x1, #0x0                // =0
               	b	<addr>
