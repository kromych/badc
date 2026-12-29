
array_alias_param_outer_bracket.aarch64:	file format elf64-littleaarch64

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
               	mov	x1, sp
               	mov	x0, #0x1                // =1
               	str	x0, [sp]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0x18]
               	mov	x2, #0xb                // =11
               	str	x2, [sp, #0x20]
               	mov	x2, #0xc                // =12
               	str	x2, [sp, #0x38]
               	mov	x2, #0x15               // =21
               	str	x2, [sp, #0x40]
               	mov	x2, #0x16               // =22
               	str	x2, [sp, #0x58]
               	add	x2, x1, #0x20
               	sub	x1, x2, x1
               	cmp	x1, #0x20
               	b.eq	<addr>
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x20]
               	str	x0, [sp, #0x38]
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
