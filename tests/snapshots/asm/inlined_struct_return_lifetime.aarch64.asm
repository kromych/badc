
inlined_struct_return_lifetime.aarch64:	file format elf64-littleaarch64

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

<returned_twice>:
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	mov	x2, #0xa                // =10
               	strh	w2, [x1, #0x20]
               	ret

<one_of_two>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	adrp	x2, <page>
               	mov	x3, #0xa                // =10
               	strh	w3, [x2, #0x20]
               	cbz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_one>:
               	adrp	x1, <page>
               	adrp	x0, <page>
               	mov	x2, #0xa                // =10
               	strh	w2, [x0, #0x20]
               	mov	x0, #0x0                // =0
               	str	w0, [x1, #0x24]
               	ret

<check_three>:
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x1, <page>
               	mov	x2, #0xa                // =10
               	strh	w2, [x1, #0x20]
               	cbz	w0, <addr>
               	mov	x2, #0x4                // =4
               	mov	x0, #0x5                // =5
               	mov	x1, #0x6                // =6
               	stp	x2, x0, [x3]
               	str	x1, [x3, #0x10]
               	mov	x3, #0x64               // =100
               	add	x0, x0, x0, lsl #2
               	lsl	x0, x0, #1
               	madd	x0, x2, x3, x0
               	add	x0, x0, x1
               	ret
               	mov	x2, #0x1                // =1
               	mov	x0, #0x2                // =2
               	mov	x1, #0x3                // =3
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x9                // =9
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	bl	<addr>
               	cmp	x0, #0x1c8
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	cmp	x0, #0x7b
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
