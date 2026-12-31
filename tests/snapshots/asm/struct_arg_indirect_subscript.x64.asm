
struct_arg_indirect_subscript.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	vmulsd	<rip>, %xmm1, %xmm2
               	vfmadd231sd	<rip>, %xmm0, %xmm2 # xmm2 = (xmm0 * mem) + xmm2
               	vaddsd	<rip>, %xmm2, %xmm2
               	ucomisd	<rip>, %xmm2
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	vmulsd	<rip>, %xmm1, %xmm1
               	vfmadd132sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	vaddsd	<rip>, %xmm0, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	xorl	%eax, %eax
               	retq
