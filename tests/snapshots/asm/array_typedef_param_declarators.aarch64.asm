
array_typedef_param_declarators.aarch64:	file format elf64-littleaarch64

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
               	mov	x0, #0x0                // =0
               	ret

<grouped>:
               	ldrsw	x0, [x0, #0x14]
               	ret

<grouped_abstract>:
               	ldrsw	x0, [x0, #0x14]
               	ret

<lone>:
               	ldrsw	x0, [x0, #0x8]
               	ret

<open_leading>:
               	ldrsw	x0, [x0, #0x4]
               	ret

<open_grouped>:
               	ldrsw	x0, [x0, #0x4]
               	ret

<plain>:
               	ldrsw	x0, [x0, #0x8]
               	ret

<parenthesized>:
               	ldrsw	x0, [x0, #0x8]
               	ret

<bounded>:
               	ldrsw	x0, [x0, #0x14]
               	ret

<leading>:
               	ldrsw	x0, [x0, #0x8]
               	ret

<pointers>:
               	ldr	x0, [x0, #0x8]
               	ldrsw	x0, [x0, #0x8]
               	ret
