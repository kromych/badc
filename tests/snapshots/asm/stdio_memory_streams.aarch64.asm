
stdio_memory_streams.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x0, #0x63               // =99
               	stp	xzr, x0, [sp, #0x18]
               	add	x0, sp, #0x18
               	add	x1, sp, #0x20
               	bl	<addr>
               	mov	x20, x0
               	cbnz	x20, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2a               // =42
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x20]
               	cmp	x0, #0x6
               	b.ne	<addr>
               	ldr	x0, [sp, #0x18]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x21, #0x0               // =0
               	mov	x1, x20
               	mov	x0, #0x78               // =120
               	bl	<addr>
               	add	x21, x21, #0x1
               	mov	x17, #0x2710            // =10000
               	cmp	w21, w17
               	b.lt	<addr>
               	mov	x0, x20
               	mov	x1, #0x2                // =2
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x20]
               	cmp	x0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x20]
               	cmp	x0, #0x6
               	b.ne	<addr>
               	ldr	x0, [sp, #0x18]
               	ldr	w1, [x0]
               	mov	x17, #0x6261            // =25185
               	movk	x17, #0x650a, lsl #16
               	eor	x1, x1, x17
               	ldrh	w2, [x0, #0x4]
               	mov	x17, #0x646e            // =25710
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbz	w1, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	bl	<addr>
               	add	x0, sp, #0x40
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldrb	w16, [x1, #0x8]
               	strb	w16, [x0, #0x8]
               	str	wzr, [sp, #0x28]
               	add	x1, sp, #0x30
               	str	xzr, [x1]
               	bl	<addr>
               	mov	x1, x0
               	add	x0, sp, #0x40
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	cbz	x20, <addr>
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x28
               	add	x3, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x2
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x28]
               	cmp	w0, #0xc
               	b.ne	<addr>
               	add	x0, sp, #0x30
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cmn	x0, #0x1
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x2323             // =8995
               	movk	x0, #0x2323, lsl #16
               	movk	x0, #0x2323, lsl #32
               	movk	x0, #0x2323, lsl #48
               	str	x0, [sp, #0x50]
               	str	x0, [sp, #0x58]
               	add	x0, sp, #0x50
               	mov	x1, #0x10               // =16
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	add	x0, sp, #0x60
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	mov	x1, #0x10               // =16
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x60
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	add	x0, sp, #0x38
               	str	xzr, [x0]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x20               // =32
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	mov	x3, x20
               	add	x0, sp, #0x38
               	mov	x1, #0x1                // =1
               	mov	x2, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x7
               	b.ne	<addr>
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
