
indirect_call_mixed_fp_int_args.x64:	file format elf64-x86-64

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
               	movl	<rip>, %eax # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	leal	0x2(%rax), %ecx
               	vmulsd	<rip>, %xmm0, %xmm0
               	cvttsd2si	%xmm0, %rdx
               	addl	%edx, %eax
               	addl	%ecx, %eax
               	addl	$0x19, %eax
               	addl	$0x3, %eax
               	addl	$0x7, %eax
               	cmpl	$0x40, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	retq
