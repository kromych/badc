
inline_asm_x64_staged_operand_pool.x64:	file format elf64-x86-64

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

<two_r>:
               	movl	$0x29, %ecx
               	leaq	0x1(%rcx), %rax
               	retq

<main>:
               	pushq	%rax
               	movl	$0x29, %edi
               	callq	<addr>
               	cmpq	$0x2a, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %ecx
               	movl	$0x2, %edx
               	movl	$0x27, %esi
               	leaq	(%rcx,%rdx), %rax
               	addq	%rsi, %rax
               	cmpq	$0x2a, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
