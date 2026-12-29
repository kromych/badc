
struct_array_init_from_lvalue.aarch64:	file format elf64-littleaarch64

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
               	mov	x4, #0x0                // =0
               	mov	x0, #0x8                // =8
               	mov	x1, sp
               	mov	x2, #0x3                // =3
               	stp	x0, x2, [sp]
               	mov	x2, #0x2                // =2
               	add	x3, sp, #0x10
               	str	x2, [sp, #0x10]
               	mov	x2, #0x1                // =1
               	str	x2, [sp, #0x18]
               	add	x2, x3, #0x10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldr	x1, [sp, #0x10]
               	ldr	x2, [sp]
               	orr	x1, x1, x2
               	cmp	x1, #0xa
               	b.eq	<addr>
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x4
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
