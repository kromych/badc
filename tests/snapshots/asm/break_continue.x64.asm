
break_continue.x64:	file format elf64-x86-64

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
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	%eax, %edx
               	andl	$0x1, %edx
               	leaq	(%rcx,%rax), %rsi
               	testl	%edx, %edx
               	cmovneq	%rsi, %rcx
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0xa, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq
