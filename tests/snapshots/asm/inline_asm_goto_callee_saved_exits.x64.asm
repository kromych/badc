
inline_asm_goto_callee_saved_exits.x64:	file format elf64-x86-64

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

<leaves_by_patched_branch>:
               	pushq	%rbx
               	leaq	<rip>, %rax # <addr>
               	movq	$0x0, %rbx
               	jmpq	*%rax
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
               	leaq	0x1(%rdi), %rax
               	popq	%rbx
               	retq

<main>:
               	pushq	%rax
               	pushq	%rbx
               	pushq	%r12
               	movl	$0x6, %edi
               	callq	<addr>
               	cmpq	$0x7, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r12
               	popq	%rbx
               	popq	%r11
               	retq
               	movq	$0x65, %rbx
               	movq	$0x6, %rdi
               	callq	<addr>
               	addq	%rbx, %rax
               	movq	%rax, %r12
               	cmpq	$0x6c, %r12
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r12
               	popq	%rbx
               	popq	%r11
               	retq
               	movl	$0x2a, %eax
               	popq	%r12
               	popq	%rbx
               	popq	%r11
               	retq
