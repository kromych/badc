
register_var_asm_operand.x64:	file format elf64-x86-64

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

<through_r12>:
               	pushq	%r12
               	movq	%rdi, %r12
               	movq	%r12, %rax
               	popq	%r12
               	retq

<main>:
               	pushq	%r12
               	movl	$0x2a, %r12d
               	movq	%r12, %rax
               	cmpq	$0x2a, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r12
               	retq
               	movq	$-0x7, %r12
               	movq	%r12, %rax
               	cmpq	$-0x7, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r12
               	retq
               	xorl	%eax, %eax
               	popq	%r12
               	retq
