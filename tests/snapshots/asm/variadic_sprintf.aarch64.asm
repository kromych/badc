
variadic_sprintf.aarch64:	file format elf64-littleaarch64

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
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x0, #0x40               // =64
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xb                // =11
               	mov	x3, #0x16               // =22
               	mov	x4, #0x21               // =33
               	mov	x5, #0x2c               // =44
               	bl	<addr>
               	cmp	w0, #0xb
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	ldr	x0, [x20]
               	mov	x17, #0x3131            // =12593
               	movk	x17, #0x3220, lsl #16
               	movk	x17, #0x2032, lsl #32
               	movk	x17, #0x3333, lsl #48
               	eor	x0, x0, x17
               	ldur	w1, [x20, #0x7]
               	mov	x17, #0x2033            // =8243
               	movk	x17, #0x3434, lsl #16
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
