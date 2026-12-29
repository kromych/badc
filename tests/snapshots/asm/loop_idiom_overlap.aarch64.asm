
loop_idiom_overlap.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	xzr, [x0]
               	str	xzr, [x0, #0x8]
               	str	xzr, [x0, #0x10]
               	str	xzr, [x0, #0x18]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w16, [x1]
               	strh	w16, [x0]
               	ldrb	w16, [x1, #0x2]
               	strb	w16, [x0, #0x2]
               	ldrb	w1, [x0]
               	strb	w1, [x0, #0x3]
               	ldrb	w2, [x0, #0x1]
               	strb	w2, [x0, #0x4]
               	ldrb	w3, [x0, #0x2]
               	strb	w3, [x0, #0x5]
               	strb	w1, [x0, #0x6]
               	strb	w2, [x0, #0x7]
               	strb	w3, [x0, #0x8]
               	strb	w1, [x0, #0x9]
               	strb	w2, [x0, #0xa]
               	strb	w3, [x0, #0xb]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	xzr, [x0]
               	str	xzr, [x0, #0x8]
               	str	xzr, [x0, #0x10]
               	str	xzr, [x0, #0x18]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldrh	w16, [x1, #0x8]
               	strh	w16, [x0, #0x8]
               	ldur	w1, [x0, #0x3]
               	ldurh	w2, [x0, #0x7]
               	ldrb	w3, [x0, #0x9]
               	str	w1, [x0]
               	strh	w2, [x0, #0x4]
               	strb	w3, [x0, #0x6]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	wzr, [x0, #0xc]
               	str	xzr, [x0, #0x10]
               	str	xzr, [x0, #0x18]
               	mov	x1, #0x7978             // =31096
               	strh	w1, [x0]
               	ldrb	w1, [x0]
               	strb	w1, [x0, #0x2]
               	ldrb	w2, [x0, #0x1]
               	strb	w2, [x0, #0x3]
               	strb	w1, [x0, #0x4]
               	strb	w2, [x0, #0x5]
               	strb	w1, [x0, #0x6]
               	strb	w2, [x0, #0x7]
               	strb	w1, [x0, #0x8]
               	strb	w2, [x0, #0x9]
               	strb	w1, [x0, #0xa]
               	strb	w2, [x0, #0xb]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
