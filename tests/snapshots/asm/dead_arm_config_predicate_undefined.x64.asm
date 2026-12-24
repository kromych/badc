
dead_arm_config_predicate_undefined.x64:	file format elf64-x86-64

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

<dispatch>:
               	movq	(%rdi), %rax
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	addl	$0xa, %ecx
               	andl	$0x8, %eax
               	movl	$0x1, %edx
               	xorl	%esi, %esi
               	testl	%eax, %eax
               	cmoveq	%rsi, %rdx
               	leal	(%rcx,%rdx), %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
