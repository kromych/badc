
libc_fp_return_value.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	ucomisd	<rip>, %xmm0
               	movq	%rcx, %r10
               	cmovneq	%rax, %r10
               	cmovpq	%rax, %r10
               	movq	%r10, 0x8(%rsp)
               	movss	<rip>, %xmm0
               	movss	<rip>, %xmm1
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpq	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
