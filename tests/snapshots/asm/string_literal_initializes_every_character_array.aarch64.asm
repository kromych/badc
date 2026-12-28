
string_literal_initializes_every_character_array.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x60
               	add	x0, sp, #0x30
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrb	w16, [x1, #0x10]
               	strb	w16, [x0, #0x10]
               	add	x1, sp, #0x48
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldrb	w16, [x2, #0x10]
               	strb	w16, [x1, #0x10]
               	add	x1, sp, #0x8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	w16, [x2]
               	str	w16, [x1]
               	add	x1, sp, #0x10
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	w16, [x2]
               	str	w16, [x1]
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrb	w16, [x2]
               	strb	w16, [x1]
               	add	x1, sp, #0x20
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrh	w16, [x2]
               	strh	w16, [x1]
               	add	x1, sp, #0x28
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x16, [x2]
               	str	x16, [x1]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x48
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	cbz	x0, <addr>
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w1, [x0, #0x3]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x8]
               	cbz	w0, <addr>
               	mov	x0, #0x7                // =7
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	ldrb	w0, [sp, #0xa]
               	cmp	w0, #0x7a
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x12]
               	cmp	w0, #0x7a
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x18]
               	cmp	w0, #0x62
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x21]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	cmp	w0, #0x64
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
