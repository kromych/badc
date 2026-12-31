
a_pointer_member_of_a_struct_argument_reaches_the_callers_object.aarch64:	file format elf64-littleaarch64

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

<put>:
               	mov	x1, #0x2a               // =42
               	str	w1, [x0, #0x4]
               	ret

<get>:
               	ldrsw	x0, [x0, #0x4]
               	ret

<fill>:
               	mov	x1, #0xa                // =10
               	str	x1, [x0]
               	mov	x1, #0xb                // =11
               	str	x1, [x0, #0x8]
               	mov	x1, #0xc                // =12
               	str	x1, [x0, #0x10]
               	ret

<sum>:
               	ldp	x1, x0, [x0]
               	add	x0, x1, x0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x4]
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	bl	<addr>
               	ldrsw	x0, [sp, #0xc]
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	mov	x1, #0x7                // =7
               	str	w1, [sp, #0x14]
               	bl	<addr>
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	stp	xzr, xzr, [x0]
               	str	xzr, [x0, #0x10]
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0xa
               	b.ne	<addr>
               	ldr	x0, [sp, #0x38]
               	cmp	x0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x18
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	mov	x1, #0x9                // =9
               	str	x1, [sp, #0x18]
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	cmp	x0, #0xf
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
