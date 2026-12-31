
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
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	str	xzr, [x1]
               	str	xzr, [x1, #0x8]
               	str	xzr, [x1, #0x10]
               	str	xzr, [x1, #0x18]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrh	w16, [x2]
               	strh	w16, [x1]
               	ldrb	w16, [x2, #0x2]
               	strb	w16, [x1, #0x2]
               	ldrb	w2, [x1]
               	strb	w2, [x1, #0x3]
               	ldrb	w3, [x1, #0x1]
               	strb	w3, [x1, #0x4]
               	ldrb	w4, [x1, #0x2]
               	strb	w4, [x1, #0x5]
               	strb	w2, [x1, #0x6]
               	strb	w3, [x1, #0x7]
               	strb	w4, [x1, #0x8]
               	strb	w2, [x1, #0x9]
               	strb	w3, [x1, #0xa]
               	strb	w4, [x1, #0xb]
               	ldr	x2, [x1]
               	mov	x17, #0x6261            // =25185
               	movk	x17, #0x6163, lsl #16
               	movk	x17, #0x6362, lsl #32
               	movk	x17, #0x6261, lsl #48
               	eor	x2, x2, x17
               	ldr	w1, [x1, #0x8]
               	mov	x17, #0x6163            // =24931
               	movk	x17, #0x6362, lsl #16
               	eor	x1, x1, x17
               	orr	x1, x2, x1
               	cbz	x1, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	xzr, [x1]
               	str	xzr, [x1, #0x8]
               	str	xzr, [x1, #0x10]
               	str	xzr, [x1, #0x18]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x16, [x2]
               	str	x16, [x1]
               	ldrh	w16, [x2, #0x8]
               	strh	w16, [x1, #0x8]
               	ldur	w2, [x1, #0x3]
               	ldurh	w3, [x1, #0x7]
               	ldrb	w4, [x1, #0x9]
               	str	w2, [x1]
               	strh	w3, [x1, #0x4]
               	strb	w4, [x1, #0x6]
               	ldr	x2, [x1]
               	mov	x17, #0x3433            // =13363
               	movk	x17, #0x3635, lsl #16
               	movk	x17, #0x3837, lsl #32
               	movk	x17, #0x3739, lsl #48
               	eor	x2, x2, x17
               	ldrh	w1, [x1, #0x8]
               	mov	x17, #0x3938            // =14648
               	eor	x1, x1, x17
               	orr	x1, x2, x1
               	cbz	x1, <addr>
               	mov	x0, #0x2                // =2
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	wzr, [x1, #0xc]
               	str	xzr, [x1, #0x10]
               	str	xzr, [x1, #0x18]
               	mov	x2, #0x7978             // =31096
               	strh	w2, [x1]
               	ldrb	w2, [x1]
               	strb	w2, [x1, #0x2]
               	ldrb	w3, [x1, #0x1]
               	strb	w3, [x1, #0x3]
               	strb	w2, [x1, #0x4]
               	strb	w3, [x1, #0x5]
               	strb	w2, [x1, #0x6]
               	strb	w3, [x1, #0x7]
               	strb	w2, [x1, #0x8]
               	strb	w3, [x1, #0x9]
               	strb	w2, [x1, #0xa]
               	strb	w3, [x1, #0xb]
               	ldr	x2, [x1]
               	mov	x17, #0x7978            // =31096
               	movk	x17, #0x7978, lsl #16
               	movk	x17, #0x7978, lsl #32
               	movk	x17, #0x7978, lsl #48
               	eor	x2, x2, x17
               	ldr	w1, [x1, #0x8]
               	mov	x17, #0x7978            // =31096
               	movk	x17, #0x7978, lsl #16
               	eor	x1, x1, x17
               	orr	x1, x2, x1
               	cbz	x1, <addr>
               	mov	x0, #0x3                // =3
               	ret
               	ret
