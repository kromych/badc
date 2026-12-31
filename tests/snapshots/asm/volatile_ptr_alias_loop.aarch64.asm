
volatile_ptr_alias_loop.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x10
               	mov	x0, #0x0                // =0
               	str	w0, [sp, #0x8]
               	b	<addr>
               	ldrsw	x1, [sp, #0x8]
               	add	x1, x1, #0x1
               	str	w1, [sp, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0xa
               	b.gt	<addr>
               	ldrsw	x1, [sp, #0x8]
               	cmp	w1, #0x3
               	b.lt	<addr>
               	cmp	w0, #0x3
               	mov	x17, #0x2               // =2
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
