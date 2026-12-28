
inline_asm_reg_var_inout.aarch64:	file format elf64-littleaarch64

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
               	mov	x16, #0x4               // =4
               	str	x16, [sp]
               	ldr	x0, [sp]
               	add	x0, x0, #0x1
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x1               // =1
               	str	x16, [sp]
               	mov	x16, #0x2               // =2
               	str	x16, [sp, #0x8]
               	mov	x16, #0x3               // =3
               	str	x16, [sp, #0x10]
               	mov	x16, #0x4               // =4
               	str	x16, [sp, #0x18]
               	mov	x16, #0x5               // =5
               	str	x16, [sp, #0x20]
               	mov	x16, #0x6               // =6
               	str	x16, [sp, #0x28]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0x8]
               	ldr	x2, [sp, #0x10]
               	ldr	x3, [sp, #0x18]
               	ldr	x4, [sp, #0x20]
               	ldr	x5, [sp, #0x28]
               	add	x0, x0, x4
               	add	x1, x1, x5
               	add	x2, x2, #0x2
               	add	x3, x3, #0x3
               	add	x0, x0, x1
               	add	x0, x0, x2
               	add	x0, x0, x3
               	cmp	x0, #0x1a
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
