
typedef_member_types.x64:	file format elf64-x86-64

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

<twice>:
               	vmulsd	<rip>, %xmm0, %xmm0
               	retq

<half>:
               	vdivsd	<rip>, %xmm0, %xmm0
               	retq

<get>:
               	leaq	-<rip>, %rax # <addr>
               	retq

<get_half>:
               	leaq	-<rip>, %rax # <addr>
               	retq

<main>:
               	pushq	%rax
               	callq	<addr>
               	movsd	<rip>, %xmm0
               	callq	*%rax
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	callq	<addr>
               	movsd	<rip>, %xmm0
               	callq	*%rax
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
