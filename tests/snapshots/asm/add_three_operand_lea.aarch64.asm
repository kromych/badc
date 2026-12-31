
add_three_operand_lea.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x30
               	mov	x0, #0x3                // =3
               	str	x0, [sp, #0x28]
               	mov	x1, #0x4                // =4
               	str	x1, [sp, #0x20]
               	mov	x2, #0x5                // =5
               	str	x2, [sp, #0x18]
               	ldr	x3, [sp, #0x28]
               	ldr	x4, [sp, #0x20]
               	add	x3, x3, x4
               	cmp	x3, #0x7
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x3, [sp, #0x28]
               	ldr	x4, [sp, #0x20]
               	add	x3, x3, x4
               	ldr	x4, [sp, #0x28]
               	ldr	x5, [sp, #0x18]
               	add	x4, x4, x5
               	add	x3, x3, x4
               	cmp	x3, #0xf
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, #-0x5               // =-5
               	str	x3, [sp, #0x28]
               	ldr	x3, [sp, #0x28]
               	ldr	x4, [sp, #0x20]
               	add	x3, x3, x4
               	cmn	x3, #0x1
               	b.eq	<addr>
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9400             // =37888
               	movk	x0, #0x7735, lsl #16
               	str	w0, [sp, #0x10]
               	str	w0, [sp, #0x8]
               	ldrsw	x0, [sp, #0x10]
               	ldrsw	x3, [sp, #0x8]
               	add	x0, x0, x3
               	mov	x17, #-0xd800           // =-55296
               	movk	x17, #0xee6b, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, x1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7fffffffffffffff // =9223372036854775807
               	str	x0, [sp]
               	ldr	x0, [sp]
               	add	x0, x0, #0x1
               	mov	x17, #-0x8000000000000000 // =-9223372036854775808
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
