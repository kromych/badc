
always_inline_frame_address.aarch64:	file format elf64-littleaarch64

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

<inner>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	add	x1, x29, #0x0
               	str	x1, [x0, #0x30]
               	adrp	x0, <page>
               	add	x1, x29, #0x0
               	str	x1, [x0, #0x38]
               	adrp	x0, <page>
               	add	x1, x29, #0x0
               	ldr	x1, [x1]
               	str	x1, [x0, #0x40]
               	adrp	x0, <page>
               	add	x1, x29, #0x0
               	ldr	x1, [x1]
               	str	x1, [x0, #0x48]
               	adrp	x0, <page>
               	mov	x1, #0x1                // =1
               	str	w1, [x0, #0x20]
               	ldp	x29, x30, [sp], #0x10
               	ret

<outer>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	add	x1, x29, #0x0
               	str	x1, [x0, #0x28]
               	bl	<addr>
               	adrp	x0, <page>
               	mov	x1, #0x2                // =2
               	str	w1, [x0, #0x20]
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	bl	<addr>
               	adrp	x2, <page>
               	ldr	x0, [x2, #0x30]
               	cbz	x0, <addr>
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	cbnz	x1, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x3, <page>
               	ldr	x3, [x3, <lo12>]
               	cmp	x0, x3
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [x2, #0x30]
               	cmp	x0, x1
               	b.ne	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
