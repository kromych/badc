
main_takes_the_environment_as_its_third_parameter.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x130]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x120]
               	add	x29, sp, #0x120
               	mov	x20, x2
               	cbz	x20, <addr>
               	ldr	x0, [x20]
               	cbnz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x120]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x130
               	ret
               	add	x23, sp, #0x20
               	b	<addr>
               	add	x20, x20, #0x8
               	ldr	x0, [x20]
               	cbz	x0, <addr>
               	add	x0, x0, #0x1
               	mov	x1, #0x3d               // =61
               	bl	<addr>
               	mov	x21, x0
               	cbz	x21, <addr>
               	ldr	x1, [x20]
               	ldrb	w0, [x1]
               	cmp	w0, #0x3d
               	b.eq	<addr>
               	sub	x22, x21, x1
               	cmp	x22, #0x100
               	b.hs	<addr>
               	mov	x0, x23
               	mov	x2, x22
               	bl	<addr>
               	strb	wzr, [x23, x22]
               	mov	x0, x23
               	bl	<addr>
               	cbz	x0, <addr>
               	add	x1, x21, #0x1
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x120]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x130
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x120]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x130
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x120]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x130
               	ret
