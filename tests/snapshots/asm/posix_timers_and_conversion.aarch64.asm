
posix_timers_and_conversion.aarch64:	file format elf64-littleaarch64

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

<doubled>:
               	add	x0, x0, x0
               	ret

<declared_only>:
               	add	x0, x0, #0x1
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x180
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x0, #0x15               // =21
               	blr	x1
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0, #0x8]
               	mov	x0, #0x29               // =41
               	blr	x1
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [sp, #0x10]
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w0, [sp, #0x10]
               	cmp	w0, #0x7a
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0x7a               // =122
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x18]
               	cmp	w0, #0x7a
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	xzr, [sp, #0x98]
               	str	xzr, [sp, #0xa0]
               	str	xzr, [sp, #0xa8]
               	str	xzr, [sp, #0xb0]
               	str	xzr, [sp, #0xb8]
               	str	xzr, [sp, #0xc0]
               	str	xzr, [sp, #0xc8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x98
               	bl	<addr>
               	cbz	x0, <addr>
               	ldrb	w0, [x0]
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0xac]
               	cmp	w0, #0x7c
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0xa8]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0xa4]
               	cmp	w0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	cmn	x1, #0x1
               	b.ne	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	mov	x2, #0x6968             // =26984
               	strh	w2, [sp, #0x20]
               	str	x0, [sp, #0x30]
               	add	x0, sp, #0x28
               	str	x0, [sp, #0x38]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0x40]
               	mov	x0, #0x8                // =8
               	str	x0, [sp, #0x48]
               	str	x1, [sp]
               	mov	x0, x1
               	add	x1, sp, #0x30
               	add	x2, sp, #0x40
               	add	x3, sp, #0x38
               	add	x4, sp, #0x48
               	bl	<addr>
               	ldr	x1, [sp]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x40]
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x48]
               	cmp	x0, #0x6
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x28]
               	cmp	w0, #0x68
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	cmp	w0, #0x69
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x1
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	xzr, [sp, #0xd0]
               	mov	x0, #0x100000000        // =4294967296
               	str	xzr, [sp, #0xe0]
               	str	xzr, [sp, #0xe8]
               	str	xzr, [sp, #0xf0]
               	str	xzr, [sp, #0xf8]
               	str	xzr, [sp, #0x100]
               	str	xzr, [sp, #0x108]
               	str	x0, [sp, #0xd8]
               	mov	x0, #0x1                // =1
               	add	x1, sp, #0xd0
               	add	x2, sp, #0x50
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	str	x1, [sp, #0x58]
               	str	x1, [sp, #0x60]
               	mov	x0, #0xe10              // =3600
               	str	x0, [sp, #0x68]
               	str	x1, [sp, #0x70]
               	ldr	x0, [sp, #0x50]
               	mov	x3, x1
               	add	x2, sp, #0x58
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	xzr, [sp, #0x78]
               	str	xzr, [sp, #0x80]
               	str	xzr, [sp, #0x88]
               	str	xzr, [sp, #0x90]
               	ldr	x0, [sp, #0x50]
               	add	x1, sp, #0x78
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x88]
               	cmp	x0, #0x0
               	b.le	<addr>
               	cmp	x0, #0xe10
               	b.le	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x50]
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x50]
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x110
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x110]
               	cmp	x0, #0x0
               	b.lt	<addr>
               	ldr	x0, [sp, #0x130]
               	cbz	x0, <addr>
               	ldr	w0, [sp, #0x178]
               	cbnz	w0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x1
               	b.lt	<addr>
               	bl	<addr>
               	sxtw	x0, w0
               	str	x0, [sp, #0x8]
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	x16, [sp, #0x8]
               	cmp	x16, x0
               	b.ge	<addr>
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xfa               // =250
               	bl	<addr>
               	mov	x1, x0
               	cmn	x1, #0x1
               	b.eq	<addr>
               	str	x1, [sp]
               	mov	x0, #0xf9               // =249
               	bl	<addr>
               	ldr	x1, [sp]
               	cmp	x1, x0
               	b.ge	<addr>
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
