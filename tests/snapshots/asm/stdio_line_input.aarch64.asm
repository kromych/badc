
stdio_line_input.aarch64:	file format elf64-littleaarch64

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
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	bl	<addr>
               	mov	x20, x0
               	stp	xzr, xzr, [sp, #0x20]
               	cbnz	x20, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x3, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	mov	x2, #0x6                // =6
               	bl	<addr>
               	cmp	x0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x1, x20
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x3, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	mov	x2, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	x2, x20
               	add	x0, sp, #0x20
               	add	x1, sp, #0x28
               	bl	<addr>
               	cmp	x0, #0x4
               	b.ne	<addr>
               	ldr	x0, [sp, #0x20]
               	cbz	x0, <addr>
               	ldr	x1, [sp, #0x28]
               	cmp	x1, #0x5
               	b.hs	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	ldr	w1, [x0]
               	mov	x17, #0x6e6f            // =28271
               	movk	x17, #0xa65, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	ldrb	w0, [x0, #0x4]
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x2, x20
               	add	x0, sp, #0x20
               	add	x1, sp, #0x28
               	bl	<addr>
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	ldr	x0, [sp, #0x20]
               	ldr	w1, [x0]
               	mov	x17, #0x7774            // =30580
               	movk	x17, #0x6f00, lsl #16
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0x4]
               	mov	x17, #0xa               // =10
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrb	w0, [x0, #0x5]
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x2, x20
               	add	x0, sp, #0x20
               	add	x1, sp, #0x28
               	bl	<addr>
               	cmp	x0, #0x5
               	b.ne	<addr>
               	ldr	x0, [sp, #0x20]
               	ldr	w1, [x0]
               	mov	x17, #0x6874            // =26740
               	movk	x17, #0x6572, lsl #16
               	eor	x1, x1, x17
               	ldrb	w0, [x0, #0x4]
               	mov	x17, #0x65              // =101
               	eor	x0, x0, x17
               	orr	x0, x1, x0
               	cbz	w0, <addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x2, x20
               	add	x0, sp, #0x20
               	add	x1, sp, #0x28
               	bl	<addr>
               	cmn	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x0, x20
               	bl	<addr>
               	bl	<addr>
               	mov	x20, x0
               	cbnz	x20, <addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	tbz	x0, #0x3f, <addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x0, x20
               	bl	<addr>
               	ldr	x0, [sp, #0x20]
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	x0, [sp, #0x20]
               	cbnz	x0, <addr>
               	mov	x0, #0xd                // =13
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0x28]
               	mov	x3, x20
               	add	x0, sp, #0x20
               	add	x1, sp, #0x28
               	mov	x2, #0x3a               // =58
               	bl	<addr>
               	cmp	x0, #0x6
               	b.ne	<addr>
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0x7
               	b.hs	<addr>
               	mov	x0, #0xe                // =14
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	ldr	x0, [sp, #0x20]
               	ldr	w1, [x0]
               	mov	x17, #0x6c61            // =27745
               	movk	x17, #0x6870, lsl #16
               	eor	x1, x1, x17
               	ldrh	w2, [x0, #0x4]
               	mov	x17, #0x3a61            // =14945
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrb	w0, [x0, #0x6]
               	cbz	w0, <addr>
               	mov	x0, #0xf                // =15
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x3, x20
               	add	x0, sp, #0x20
               	add	x1, sp, #0x28
               	mov	x2, #0x3a               // =58
               	bl	<addr>
               	cmp	x0, #0x4
               	b.ne	<addr>
               	ldr	x0, [sp, #0x20]
               	ldr	w1, [x0]
               	mov	x17, #0x6562            // =25954
               	movk	x17, #0x6174, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	bl	<addr>
               	str	x0, [sp, #0x18]
               	ldr	x16, [sp, #0x18]
               	cbnz	x16, <addr>
               	mov	x0, #0x11               // =17
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	ldr	x0, [sp, #0x18]
               	bl	<addr>
               	mov	x20, x0
               	tbz	w20, #0x1f, <addr>
               	mov	x0, #0x12               // =18
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2a               // =42
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x14               // =20
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x0, x20
               	add	x1, sp, #0x30
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	cmp	x0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x15               // =21
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	ldr	x0, [sp, #0x30]
               	mov	x17, #0x6f63            // =28515
               	movk	x17, #0x6e75, lsl #16
               	movk	x17, #0x3d74, lsl #32
               	movk	x17, #0x3234, lsl #48
               	eor	x0, x0, x17
               	ldrb	w1, [sp, #0x38]
               	mov	x17, #0xa               // =10
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x16               // =22
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	ldr	x0, [sp, #0x18]
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
